use super::alternatives::many_cases;
use super::check::Check;
use super::chosen::chosen_results;
use super::files::{config, has_start_values};
use super::loops::endless;
use super::messages::asked_queries;
use super::names::{defined_names, name_in_use, owner, rule_of};
use super::reachable::reachable;
use super::results::results;
use super::start::arguments_of;
use super::tables::{cases, errors, events, lost_errors, message, method, public_enums, subclasses, throwables, variants};
use super::{ENUM_CASES, Model, Results, VALUES};
use crate::api::getters;
use crate::checks::{self, Facts, cleanup_runs_after_cancel};
use crate::children::spent;
use crate::class_names::subclasses_named;
use crate::compiler::{Compiler, FORGOTTEN_BY_CONDITIONS, OPAQUE};
use crate::error::{Error, Result};
use crate::options::{Alternatives, Arguments, ModelOptions, Standard};
use crate::property_values::missing_values;
use crate::rules::{self, Call, Expression, Names, Test, Verdict};
use crate::sites::{Definitions, Sites};
use crate::types::{Kind, Objects, Type, Types, variadic};
use crate::{api, tla};
use indexmap::IndexSet;
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Mutex;
use std::time::Duration;

const SPECIFICATION: &str = include_str!("../specification.tla");
const STATE_LEVEL_GUARD: &str = "state = state";
const INITIAL: &str = "Runtime!Initial";
const PREPARED: &str = "Prepared(s) == s";
const RUN: &str = "Runtime!Run(state, events)";
const DELIVER: &str = "
    /\\ state' = Runtime!Run(state, events)
    /\\ batch' = events
";
const DELIVER_EACH_GUESS: &str = "
    LET runs == Runtime!Runs(state, events) IN
    \\E index \\in DOMAIN runs :
        /\\ state' = [runs[index] EXCEPT !.choices = <<>>]
        /\\ batch' = events \\o runs[index].choices
";
const GUESSED_RUN: &str = "[runs[index] EXCEPT !.choices = <<>>]";
const DESCRIBED: &str =
    "Described(failure, fields) == LET asked == DOMAIN fields \\cap Details IN IF asked = {} THEN failure ELSE [name \\in asked |-> fields[name]] @@ failure";
const NO_CLOSURE: &str = "[pc |-> \"\", up |-> 0, vars |-> <<>>]";
pub(crate) const MEMORY: u32 = 1024;
pub(crate) const CANCELED_FAILURE: &str = "Temporal\\Exception\\Failure\\CanceledFailure";
type Translated = (Model, Option<Sites>, BTreeSet<String>);
const ARRAY_INPUT: &str = "other elements of an array input";

impl Model {
    pub(crate) fn translate(types: &Types, class: &str, options: &ModelOptions, world: Option<&Results>, name: &str, replay: bool) -> Result<Translated> {
        let project = types.project;
        project.concrete(class)?;
        let deadline = options.seconds.map(|seconds| spent() + Duration::from_secs(seconds));
        let workflow = project.workflow(class)?;
        let mut compiler = Compiler::new(project, types, replay);
        compiler.questions = options.questions.clone();

        if let Some(name) = options.properties.keys().next().filter(|_| options.max_operations.is_some()) {
            return Err(Error::Project(format!("The property {name} does not work with maxOperations. Write it as a rule.")));
        }
        if options.batch_size == 0 {
            return Err(Error::Project("The option batchSize must be 1 or more.".into()));
        }
        let arguments: Vec<&Value> = options.arguments.tuples().into_iter().flat_map(|(_, values)| values).collect();
        let kinds: Vec<&rules::Kind> = options.rules.values().map(|rule| &rule.kind).collect();
        let values = [
            ("arguments", tla::without_floats(&json!(arguments))),
            ("results", json!(options.results)),
            ("signals", tla::without_floats(&json!(options.signals))),
            ("updates", tla::without_floats(&json!(options.updates))),
            ("rules", json!(kinds)),
        ];
        if let Some((option, number)) = values.iter().find_map(|(option, value)| Some((option, tla::outside_the_model(value)?))) {
            return Err(Error::Project(format!(
                "The option \"{option}\" contains the number {number}. The model has only integers from -{0} to {0}.",
                tla::LARGEST_INTEGER
            )));
        }
        if let Arguments::Named(tuples) = &options.arguments {
            if tuples.is_empty() {
                return Err(Error::Project("The arguments have no tuple.".into()));
            }
            if let Some(name) = tuples.keys().find(|name| !tla::is_identifier(name)) {
                return Err(Error::Project(format!("The tuple name {name} is not an identifier.")));
            }
        }
        let registrations = project.registrations(class)?;
        let asked = asked_queries(&json!(kinds));
        let signals = workflow.messages(&registrations, "signal", options.signals.keys());
        let updates = workflow.messages(&registrations, "update", options.updates.keys());
        let mut handlers = vec![];
        let arguments = arguments_of(types, class, options)?;
        for (tuple, arguments) in arguments.tuples() {
            let main = compiler.workflow(class, &workflow.handler, arguments)?;
            let condition = match tuple {
                Some(name) => format!("kind = \"workflow\" /\\ message.arguments = {}", tla::string(name)),
                None => "kind = \"workflow\"".into(),
            };
            handlers.push((condition, main));
        }
        let mut validators = vec![];
        let late = || deadline.is_some_and(|deadline| spent() >= deadline);
        for (name, arguments) in variants(&options.signals) {
            if late() {
                break;
            }
            let Some(method) = method(&workflow.signals, &signals, name, "signal")? else { continue };
            let handler = compiler.handler(class, method, arguments, "signal")?;
            handlers.push((format!("kind = \"signal\" /\\ message = {}", message(name, arguments)), handler));
        }
        for (name, arguments) in variants(&options.updates) {
            if late() {
                break;
            }
            let Some(method) = method(&workflow.updates, &updates, name, "update")? else { continue };
            let handler = compiler.handler(class, method, arguments, "update")?;
            handlers.push((format!("kind = \"update\" /\\ message = {}", message(name, arguments)), handler));
            if let Some((_, validator)) = workflow.validators.iter().find(|(other, _)| other == name) {
                let validator = compiler.validator(class, validator, arguments)?;
                validators.push((format!("message = {}", message(name, arguments)), validator));
            }
        }

        compiler.check_unknown_writes()?;
        compiler.forget_answers();
        compiler.forget_next_keys();
        let is_standard = options.standard == Standard::Switch(true);
        let mut unproven = if is_standard { compiler.mark_unproven() } else { vec![] };
        let blocks = reachable(&mut compiler);
        compiler.check_arrays()?;
        let fields = compiler.fields(class)?;
        let (results, unknown, assumed) = results(types, class, &compiler, options, world)?;
        let mut capped = vec![];
        if options.alternatives == Some(Alternatives::Types) {
            let generated = compiler.results.iter().filter(|(name, _)| options.operation(&options.results, name).is_none()).flat_map(|(_, kinds)| kinds);
            let mut kinds: Vec<Type> = generated.cloned().collect();
            if options.arguments_omitted
                && let Some(method) = project.start_method(class)?
            {
                for parameter in &method.parameters {
                    let kind = types.declared(parameter.hint.as_ref())?;
                    if let (Kind::Object, Some(object)) = (kind.kind, kind.class.as_deref())
                        && project.is_own(object)
                    {
                        for (_, enumeration) in public_enums(project, types, object)? {
                            if project.cases(&enumeration)?.len() > ENUM_CASES && !capped.contains(&enumeration) {
                                capped.push(enumeration);
                            }
                        }
                    }
                    kinds.push(kind);
                }
            }
            for kind in &kinds {
                if let Some(enumeration) = many_cases(project, kind)?
                    && !capped.contains(&enumeration)
                {
                    capped.push(enumeration);
                }
            }
        }
        let mut fixed_inputs = vec![];
        if options.alternatives == Some(Alternatives::Types) {
            let generated = compiler.results.iter().filter(|(name, _)| options.operation(&options.results, name).is_none()).flat_map(|(_, kinds)| kinds);
            let mut inputs: Vec<Type> = generated.cloned().collect();
            if options.arguments_omitted
                && let Some(method) = project.start_method(class)?
            {
                for parameter in &method.parameters {
                    let declared = types.declared(parameter.hint.as_ref())?;
                    inputs.push(if parameter.variadic { variadic(declared, vec![]) } else { declared });
                }
            }
            for kind in inputs {
                let missing = match (kind.kind, kind.class.as_deref()) {
                    (Kind::Object, Some(object)) if project.is_own(object) => missing_values(types, object, options.breadth)?,
                    (Kind::Array, None) => vec![ARRAY_INPUT.to_string()],
                    _ => continue,
                };
                for input in missing {
                    if !fixed_inputs.contains(&input) {
                        fixed_inputs.push(input);
                    }
                }
            }
        }
        fixed_inputs.extend(compiler.unnamed.iter().cloned());
        let chosen = chosen_results(types, &compiler, options)?;
        let mut cancels = compiler.scopes;
        for caught in compiler.caught.values() {
            cancels |= project.is_a(caught, CANCELED_FAILURE)?;
        }
        let names = Names {
            class,
            types: Some(types),
            classes: Some(types),
            operations: Some(world.unwrap_or(&results).keys().chain(&unknown).map(String::as_str).collect::<IndexSet<_>>().into_iter().collect()),
            fields: fields.iter().map(|(name, _)| name.as_str()).collect(),
            messages: signals.iter().chain(&updates).copied().collect(),
            updates: updates.clone(),
            queries: workflow.messages(&registrations, "query", &asked),
            received: RefCell::default(),
            queried: RefCell::default(),
            logged: Cell::default(),
            named: RefCell::default(),
            undelivered: rules::undelivered(&signals, &updates, options),
            origins: Some(&compiler.origins),
        };
        let bounded = options.max_operations.is_some() || !compiler.bounded_loops.is_empty();
        let mut rule_checks = rules::compile(&options.rules, &names, bounded)?;
        rule_checks.retain(|check| options.rules[&check.rule].given.is_none());
        let facts = Facts {
            operations: names.operations.clone().unwrap_or_default(),
            bounded,
            cancellable: options.cancellable,
            awaits: compiler.awaits,
            cleanups: compiler.cleanups.keys().map(String::as_str).collect(),
            compensates: compiler.compensates,
            chooses: compiler.chooses,
            only: options.only_checks.as_deref(),
        };
        let mut standard = if is_standard { checks::standard(&facts) } else { vec![] };
        if let Some(name) = &options.minimum_versions {
            standard.retain(|check| check.name == *name);
        }
        let mut queries = vec![];
        let mut observed = vec![];
        for (number, call) in (1..).zip(rules::queried(&rule_checks)) {
            let given = call.arguments.as_deref().unwrap_or_default();
            let answer = match workflow.queries.iter().find(|(name, _)| *name == call.name) {
                Some((_, method)) => format!("{{{}}}", compiler.query(class, &call.name, method, given)?),
                None if registrations.iter().any(|registration| registration.kind == "query" && registration.is_dynamic) => {
                    let value = compiler.registered_query(&call.name, given, true)?;
                    format!("IF s.registry.dynamicQuery = <<>> THEN {{}} ELSE {{LET closure == s.registry.dynamicQuery IN {value}}}")
                }
                None => "{}".into(),
            };
            let answer = if registrations.iter().any(|registration| registration.kind == "query" && !registration.is_dynamic) {
                let value = compiler.registered_query(&call.name, given, false)?;
                let name = tla::string(&call.name);
                format!("IF {name} \\in DOMAIN s.registry.queries THEN {{LET closure == s.registry.queries[{name}] IN {value}}} ELSE {answer}")
            } else {
                answer
            };
            queries.push(format!("Query{number}(s) == IF s.status \\in {{\"new\", \"stuck\"}} THEN {{}} ELSE {answer}"));
            observed.push(format!("({} :> Query{number}(s))", tla::string(&rules::label(call))));
        }
        if is_standard {
            unproven.extend(compiler.mark_unproven());
        }
        let mut claims = HashSet::new();
        unproven.retain(|claim| claims.insert(claim.clone()));
        let mut initial = rules::initial(&rule_checks).unwrap_or_else(|| INITIAL.into());
        if standard.iter().any(|check| check.name == cleanup_runs_after_cancel::NAME) {
            compiler.add_field("rejected", "\"\"");
        }
        let mut specification;
        (specification, initial) = api::with_fields(SPECIFICATION.trim_end(), &initial, &compiler.extras);
        let mut run = RUN;
        let mut prepared = "s".to_string();
        if !workflow.abandoned.is_empty() {
            let handlers = workflow.abandoned.iter().map(|(kind, name)| tla::sequence([tla::string(kind), tla::string(name)]));
            prepared = format!("Runtime!Abandoning({prepared}, {})", tla::set(handlers));
        }
        if !registrations.is_empty() {
            let declared = tla::sequence(workflow.updates.iter().map(|(name, _)| tla::string(name)));
            prepared = format!("Runtime!Registering({prepared}, {declared})");
        }
        if prepared != "s" {
            initial = format!("Prepared({initial})");
            specification = specification.replacen(PREPARED, &format!("Prepared(s) == {prepared}"), 1);
        }
        if compiler.chooses {
            initial = format!("Runtime!Guessing({initial})");
            specification = specification.replacen(DELIVER, DELIVER_EACH_GUESS, 1);
            run = GUESSED_RUN;
        }
        specification = specification.replacen(INITIAL, &initial, 1);
        if !observed.is_empty() {
            queries.push(format!("Observed(s) == [queries |-> {}] @@ s", observed.join(" @@ ")));
            specification = specification.replacen(&initial, &format!("Observed({initial})"), 1).replacen(run, &format!("Observed({run})"), 1);
        }
        let mut parts = vec![format!("---- MODULE {name} ----\nEXTENDS PhpValues"), "VARIABLES state, batch\nRECURSIVE Recorded(_)".into()];
        parts.extend(subclasses(project, &compiler)?);
        parts.push(format!(
            "Details == {}",
            tla::set(
                compiler.questions.getters.union(&compiler.questions.shown).filter_map(|name| getters::find(name)).map(|getter| tla::string(getter.field))
            )
        ));
        parts.push(DESCRIBED.into());
        if compiler.chooses {
            parts.push(format!("{FORGOTTEN_BY_CONDITIONS} == {}", compiler.forgotten_by_conditions()));
        }
        parts.extend(compiler.routines.iter().map(|routine| routine.render()));
        parts.extend(compiler.conditions.iter().map(|(name, test)| format!("{name}(s, closure) == {test}")));
        parts.extend(blocks.iter().map(|block| compiler.blocks[block].render()));
        let programs = blocks.iter().map(|name| (format!("pc = {}", tla::string(name)), format!("{name}(s, c)")));
        parts.push(format!("Program(s, c) ==\n    LET pc == s.scopes[c].pc IN\n    {}", cases(programs, None)));
        let conditions = compiler.conditions.keys().map(|name| (format!("closure.pc = {}", tla::string(name)), format!("{name}(s, closure)")));
        parts.push(format!("Condition(s, closure) ==\n    {}", cases(conditions, Some("FALSE"))));
        parts.push(format!("Handler(kind, message) ==\n    {}", cases(handlers, (!registrations.is_empty()).then_some(NO_CLOSURE))));
        parts.push(format!("Validator(message) ==\n    {}", cases(validators, Some(NO_CLOSURE))));
        let externals: Vec<_> = compiler.externals.iter().filter(|name| !compiler.results.contains_key(*name)).cloned().collect();
        let values = results.iter().map(|(name, values)| (format!("name = {}", tla::string(name)), tla::set(values.iter().map(tla::literal))));
        let values = values.chain(unknown.iter().map(|name| (format!("name = {}", tla::string(name)), format!("{{{OPAQUE}}}"))));
        parts.push(format!("Results(name) ==\n    {}", cases(values, Some("{}"))));
        parts.push(format!(
            "Errors(name, limits) ==\n    {}",
            cases(errors(project, options, &mut compiler, results.keys().chain(&unknown).chain(&externals))?, Some("{}"))
        ));
        parts.push(format!("LostErrors(name, limits) ==\n    {}", cases(lost_errors(project, options, &compiler)?, Some("{}"))));
        parts.push(format!("Heap == {}", tla::sequence([tla::fields(&fields)])));
        parts.push(format!("Tuples == {}", tla::set(arguments.tuples().into_iter().filter_map(|(tuple, _)| tuple.map(tla::string)))));
        parts.push(format!("Signals == {}", events("signal", &options.signals)));
        parts.push(format!("Updates == {}", events("update", &options.updates)));
        parts.push(max_messages(options.max_messages).trim_start().into());
        parts.push(format!("BatchSize == {}", options.batch_size));
        parts.push(format!("Cancellable == {}", tla::boolean(options.cancellable)));
        parts.push(format!("DeferredHandlerStart == {}", tla::boolean(options.flags.workflow_deferred_handler_start)));
        parts.push(format!("PropagateCancellation == {}", tla::boolean(options.flags.propagate_cancellation_to_new_scopes)));
        parts.push(format!("LostAttempts == {}", options.lost_attempts));
        parts.push(format!("MinimumVersions == {}", tla::boolean(options.minimum_versions.is_some())));
        let past_the_bound = options.max_operations.map_or_else(
            || tla::boolean(false).into(),
            |maximum| {
                format!("s.status \\in {{\"new\", \"running\"}} /\\ Cardinality({{id \\in DOMAIN s.operations : s.operations[id].kind \\notin {{\"childStart\", \"nexusStart\"}}}}) > {maximum}")
            },
        );
        parts.push(format!("Cut(s) == {}", if compiler.chooses { format!("s.cut /= {{}} \\/ ({past_the_bound})") } else { past_the_bound }));
        parts.extend(queries);
        parts.push(specification);
        parts.push("Recorded(s) == Runtime!Recorded(s)".into());
        if compiler.names_classes {
            parts.insert(2, subclasses_named(project, &throwables(&compiler), &parts)?);
        }
        let text = parts.join("\n");
        let mut defined = defined_names(&[&text, VALUES]);
        defined.insert(name.into());
        let owners: HashMap<String, String> =
            standard.iter().flat_map(|check| [(check.name.clone(), check.name.clone()), (check.definition.clone(), check.name.clone())]).collect();
        defined.extend(owners.keys().cloned());
        let mut checks = vec![];
        for check in rule_checks.into_iter().chain(standard) {
            parts.push(format!("{} == {}", check.definition, check.formula));
            let started = match &check.test {
                Test::Exists { test: Expression::Started(Call { name, arguments: None }), uncut: false } if !check.holds && !check.temporal => {
                    Some(name.clone())
                }
                _ => None,
            };
            let without_a_guess = compiler.chooses.then(|| check.without_a_guess());
            checks.push(Check {
                rule: check.rule,
                name: check.name,
                definition: check.definition,
                temporal: check.temporal,
                holds: check.holds,
                failure: check.failure,
                verdict: check.verdict,
                started,
                test: Some(check.test),
                without_a_guess,
            });
        }
        for (temporal, formulas) in [(false, &options.invariants), (true, &options.properties)] {
            for (name, formula) in formulas {
                if !tla::is_identifier(name) {
                    return Err(Error::Project(format!("The formula name {name} is not an identifier.")));
                }
                if !defined.insert(name.clone()) {
                    return Err(Error::Project(format!("The formula name {name} is already in use.")));
                }
                parts.push(format!("{name} == {STATE_LEVEL_GUARD} => ({formula})"));
                checks.push(Check {
                    rule: name.clone(),
                    name: name.clone(),
                    definition: name.clone(),
                    temporal,
                    holds: true,
                    failure: rules::Failure::Message(format!("The formula {name} is violated.")),
                    verdict: Verdict::Violated,
                    started: None,
                    test: None,
                    without_a_guess: compiler.chooses.then(|| rules::or_guessed(name, temporal)),
                });
            }
        }
        for rule in options.rules.keys() {
            for name in [rule.clone(), format!("{rule}Applies"), format!("{rule}Reaches")] {
                if !defined.insert(name.clone()) {
                    let owner = match (rule_of(&name, &options.rules), owners.get(&name)) {
                        (Some(base), _) => format!("the rule {base} defines it"),
                        (None, Some(check)) => format!("the standard check {check} defines it"),
                        (None, None) => owner(&name).into(),
                    };
                    return Err(name_in_use(&name, &owner));
                }
            }
        }
        parts.push("====\n".into());

        let shown =
            fields.into_iter().map(|(name, _)| name).filter(|name| types.property(class, name).is_ok_and(|kind| kind.objects == Objects::None)).collect();
        let start_values = has_start_values(options, &arguments);
        let model = Self {
            name: name.into(),
            module: parts.join("\n\n"),
            config: config(options),
            checks,
            results,
            unknown,
            #[cfg(feature = "oracle")]
            externals: compiler.externals.clone(),
            arguments,
            positions: compiler.positions,
            cleanups: compiler.cleanups,
            shown,
            max_operations: options.max_operations,
            replay_errors: compiler.replay_errors,
            foreign_ids: compiler.foreign_ids.iter().map(|at| (at.file.to_string(), at.line)).collect(),
            assumptions: compiler.assumptions.iter().chain(&assumed).cloned().collect(),
            cancels,
            handles_cancellation: compiler.scopes || compiler.handles_cancellation,
            capped,
            fixed_inputs,
            chosen,
            found_operations: compiler.found_operations,
            versioned: compiler.versioned,
            minimum_versions: options.minimum_versions.is_some(),
            start_values,
            endless: endless(project, class)?,
            chooses: compiler.chooses,
            questions: compiler.questions,
            limits: compiler.limits,
            bounded_loops: compiler.bounded_loops,
            definitions: Definitions::default(),
            never_waits: options.signals.is_empty() && options.updates.is_empty(),
            max_messages: options.max_messages,
            unproven,
            each_message: options
                .max_messages_omitted
                .then(|| options.max_messages.max(variants(&options.signals).count() + variants(&options.updates).count())),
            memory: options.memory.unwrap_or(MEMORY),
            parallel_checks: options.parallel_checks,
            seconds: options.seconds,
            without_sampling: options.without_sampling,
            cache: options.cache.clone(),
            deadline: Mutex::new(None),
            late: late(),
        };

        Ok((model, compiler.sites, compiler.callers))
    }
}

pub(super) fn max_messages(bound: usize) -> String {
    format!("\nMaxMessages == {bound}")
}
