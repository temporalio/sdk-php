use crate::compiler::{OPERATION_ORIGIN, PROPERTY_ORIGIN, RESULT_ORIGIN};
use crate::error::{Action, Error, Result};
use crate::options::{Case, ModelOptions};
use crate::tla;
use crate::types::{Objects, Types};
use indexmap::{IndexMap, IndexSet};
use serde::{Deserialize, Deserializer, Serialize, de};
use serde_json::{Map, Value};
use std::cell::{Cell, RefCell};

pub const FINISHES_AFTER_CANCEL: &str = "StandardFinishesAfterCancel";
pub const CLEANUP_RUNS_AFTER_CANCEL: &str = "StandardCleanupRunsAfterCancel";
pub const NEVER_STOPS: &str = "StandardNeverStops";
const STATUSES: [&str; 7] = ["new", "running", "completed", "failed", "cancelled", "continued", "stuck"];
const FINISHED: &str = "Status \\in {\"completed\", \"failed\", \"cancelled\", \"continued\"}";
const OPEN: &str = "state.operations[id].status = \"open\"";
const LEFT_OPEN: &str = "state.operations[id].status = \"open\" /\\ state.operations[id].kind /= \"timer\" /\\ ~Runtime!IsDetached(state, id)";
const SENT_SIGNAL: &str = "state.operations[id].kind = \"childSignal\"";

#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub given: Option<Case>,
    pub kind: Kind,
}

impl<'de> Deserialize<'de> for Rule {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        let mut fields = Map::deserialize(deserializer)?;
        let given = fields.remove("given").map(serde_json::from_value).transpose().map_err(de::Error::custom)?;
        let kind = serde_json::from_value(Value::Object(fields)).map_err(de::Error::custom)?;

        Ok(Self { given, kind })
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Kind {
    Always(Expression),
    Never(Expression),
    When { condition: Expression, then: Expression },
    Eventually(Expression),
    LeadsTo { from: Expression, to: Expression },
    Reachable(Expression),
    Step { from: Expression, to: Expression },
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Expression {
    Status(String),
    Finished,
    Started(Call),
    Completed(Call),
    Failed(Call),
    Cancelled(Call),
    Executed(Call),
    Calls(Call),
    CalledWith {
        name: String,
        arguments: Vec<Value>,
    },
    Open(Call),
    Received(Call),
    SentSignals(Sent),
    AcceptedUpdates(Call),
    RejectedUpdates(Call),
    CompletedUpdates(Call),
    FailedUpdates(Call),
    UpdateResults(Returned),
    Result(Vec<String>),
    Property(Vec<String>),
    Continuation(Vec<String>),
    Query(Call),
    Value(Value),
    Equals(Box<Expression>, Box<Expression>),
    Less(Box<Expression>, Box<Expression>),
    Greater(Box<Expression>, Box<Expression>),
    Not(Box<Expression>),
    And(Vec<Expression>),
    Or(Vec<Expression>),
    Implies(Box<Expression>, Box<Expression>),
    OneOf(Vec<Expression>),
    #[serde(skip)]
    OpenOperation,
    #[serde(skip)]
    HandlerRunning,
    #[serde(skip)]
    PhpError,
    #[serde(skip)]
    CancelRequested,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(from = "Written", into = "Written")]
pub struct Call {
    pub name: String,
    pub arguments: Option<Vec<Value>>,
}

#[derive(Deserialize, Serialize)]
#[serde(untagged)]
enum Written {
    Name(String),
    Narrowed(Narrowed),
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Narrowed {
    name: String,
    arguments: Vec<Value>,
}

impl From<Written> for Call {
    fn from(written: Written) -> Self {
        match written {
            Written::Name(name) => Self { name, arguments: None },
            Written::Narrowed(Narrowed { name, arguments }) => Self { name, arguments: Some(arguments) },
        }
    }
}

impl From<Call> for Written {
    fn from(call: Call) -> Self {
        match call.arguments {
            None => Self::Name(call.name),
            Some(arguments) => Self::Narrowed(Narrowed { name: call.name, arguments }),
        }
    }
}

impl From<&str> for Call {
    fn from(name: &str) -> Self {
        Self { name: name.into(), arguments: None }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Sent {
    Name(String),
    Narrowed(Signal),
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Signal {
    pub name: String,
    pub arguments: Option<Vec<Value>>,
    pub child: Option<String>,
    pub workflow: Option<String>,
}

impl Sent {
    pub fn signal(&self) -> Signal {
        match self {
            Self::Name(name) => Signal { name: name.clone(), ..Signal::default() },
            Self::Narrowed(signal) => signal.clone(),
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Returned {
    pub name: String,
    pub arguments: Option<Vec<Value>>,
    pub result: Value,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Test {
    Always(Expression),
    Exists { test: Expression, uncut: bool },
    Eventually(Expression),
    Finishes,
    LeadsTo(Expression, Expression),
    Step(Expression, Expression),
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Holds,
    Violated,
    Vacuous,
    Undetermined,
    Possible,
    Error,
}

pub enum Failure {
    Message(String),
    CanFinish,
    Starts(String),
    Rejected(Option<String>),
    Reachable(String),
    Applies(String),
    Reaches(String),
}

pub const NO_PHP_ERROR: &str = "StandardNoPhpError";

const STEP_END: &str = "]_(DeliveryProgress(state))";
const MAKE_IT_HOLD: &str =
    "Give the options that make it hold: \"signals\", \"failures\", \"results\" or \"cancellable\" for more events, or a larger \"maxOperations\".";

pub fn or_guessed(formula: &str, temporal: bool) -> String {
    if temporal { format!("<>(state.guessed) \\/ ({formula})") } else { format!("state.guessed \\/ ({formula})") }
}

pub fn choice_text(choice: &Value) -> String {
    let text = |field: &str| choice[field].as_str().unwrap_or_default();

    format!("{} is {} in {}:{}", text("condition"), choice["answer"], text("file"), choice["line"])
}

pub fn possible(failure: &Failure, holds: bool, check: &str, choices: &[&Value]) -> String {
    let found = if holds { failure.message("", None) } else { format!("A run gets to the state that the check {check} looks for.") };

    format!("{found} {}", guessed(choices))
}

pub fn stopped(loops: &[String]) -> String {
    format!("The model does not run {}.", loops.join(" or "))
}

pub fn guessed(choices: &[&Value]) -> String {
    let different = |field: &str| -> IndexSet<&str> { choices.iter().filter_map(|choice| choice[field].as_str()).collect() };
    let advice: Vec<&str> = different("give").into_iter().collect();
    let reasons: String = different("reason").into_iter().map(|reason| format!(" {reason}.")).collect();
    let texts: Vec<String> = choices.iter().map(|choice| choice_text(choice)).collect();

    format!("The run takes a branch on data that the model does not know: {}.{reasons} Give {}.", texts.join(", "), advice.join(" and "))
}

impl Failure {
    pub fn message(&self, rule: &str, bound: Option<usize>) -> String {
        let stopped = bound.map_or_else(String::new, |n| format!(" before the bound maxOperations = {n} stopped a run"));
        let mut message = match self {
            Self::Message(text) => return text.clone(),
            Self::Rejected(place) => {
                let command = place.as_ref().map_or_else(|| "a command".into(), |place| format!("the command at {place}"));
                return format!("A cancelled scope rejects {command}, and the workflow ends with this error. Start the cleanup in Workflow::asyncDetached().");
            }
            Self::CanFinish => format!("No run of the workflow finishes{stopped}."),
            Self::Starts(name) => format!("No run starts {name}{stopped}."),
            Self::Reachable(undelivered) if bound.is_none() && !undelivered.is_empty() => {
                return format!("The state of the rule {rule} is not reachable.{undelivered}");
            }
            Self::Reachable(_) => format!("The state of the rule {rule} is not reachable{stopped}."),
            Self::Applies(condition) if bound.is_none() => return format!("The condition of the rule {rule} never holds: {condition}. {MAKE_IT_HOLD}"),
            Self::Applies(_) => format!("The condition of the rule {rule} never holds{stopped}."),
            Self::Reaches(goal) if bound.is_none() => return format!("The goal of the rule {rule} never holds: {goal}. {MAKE_IT_HOLD}"),
            Self::Reaches(_) => format!("The rule {rule} does not get to its goal{stopped}."),
        };
        if bound.is_some() {
            message.push_str(BOUND_ADVICE);
        }
        message
    }
}

pub const BOUND_ADVICE: &str = " Give a larger maxOperations.";

pub fn unviolated(check: &str, bound: usize, start: &str) -> String {
    format!("The check {check} found no violation before the bound maxOperations = {bound} stopped a run.{start}{BOUND_ADVICE}")
}

pub const OPERATIONS_BOUND: &str = "before the bound maxOperations";
pub const MESSAGES_ADVICE: &str = " A larger maxMessages helps only when a fixed number of messages ends the run.";

pub fn unfinished(failure: &Failure, messages: usize) -> String {
    let open = match failure {
        Failure::CanFinish => format!("No run of the workflow finishes before the bound maxMessages = {messages} stopped a run."),
        _ => format!("A run is still open after the bound maxMessages = {messages} stopped the messages."),
    };

    open + MESSAGES_ADVICE
}

pub fn unproven(assumption: &str) -> String {
    format!("No run raises a PHP error, but the model assumes that {assumption}. {}", Action::Run.text())
}

pub struct Check {
    pub rule: String,
    pub name: String,
    pub definition: String,
    pub formula: String,
    pub temporal: bool,
    pub holds: bool,
    pub failure: Failure,
    pub verdict: Verdict,
    pub counted: Vec<(String, String)>,
    pub logged: bool,
    pub queried: Vec<Call>,
    pub test: Test,
}

pub struct Names<'a> {
    pub class: &'a str,
    pub types: Option<&'a Types<'a>>,
    pub classes: Option<&'a Types<'a>>,
    pub operations: Option<Vec<&'a str>>,
    pub fields: Vec<&'a str>,
    pub messages: Vec<&'a str>,
    pub updates: Vec<&'a str>,
    pub queries: Vec<&'a str>,
    pub received: RefCell<Vec<(String, String)>>,
    pub queried: RefCell<Vec<Call>>,
    pub logged: Cell<bool>,
    pub named: RefCell<Vec<(String, String)>>,
    pub undelivered: String,
    pub origins: Option<&'a IndexMap<String, Vec<String>>>,
}

pub fn undelivered(signals: &[&str], updates: &[&str], options: &ModelOptions) -> String {
    let mut sentences = vec![];
    for (kind, names, deliveries) in [("signal", signals, &options.signals), ("update", updates, &options.updates)] {
        for name in names.iter().filter(|name| deliveries.get(**name).is_none_or(Vec::is_empty)) {
            sentences.push(format!(
                " The world permits no {kind} {name}. Give the option \"{kind}s\": {{\"{name}\": [[...]]}} with one list of arguments for each delivery, for example [[]] for one delivery with no arguments."
            ));
        }
    }
    sentences.concat()
}

pub fn compile(rules: &IndexMap<String, Rule>, names: &Names, bounded: bool) -> Result<Vec<Check>> {
    let mut checks = vec![];
    for (name, rule) in rules {
        if !tla::is_identifier(name) {
            return Err(Error::Project(format!("The rule name {name} is not an identifier.")));
        }
        let expression = |expression: &Expression| names.expression(expression, name);
        let violated = format!("The rule {name} is violated.");
        let applies = |condition: String, test: &Expression, before_the_bound: bool| Check {
            formula: if before_the_bound { format!("~(({condition}) /\\ ~Cut(state))") } else { format!("~({condition})") },
            ..Check::new(
                name,
                format!("{name}Applies"),
                false,
                false,
                Failure::Applies(serde_json::json!(test).to_string()),
                Verdict::Vacuous,
                Test::Exists { test: test.clone(), uncut: before_the_bound },
            )
        };
        let goal = |goal: String, test: &Expression| Check {
            formula: format!("~({goal})"),
            ..Check::new(
                name,
                format!("{name}Reaches"),
                false,
                false,
                Failure::Reaches(serde_json::json!(test).to_string()),
                Verdict::Vacuous,
                Test::Exists { test: test.clone(), uncut: false },
            )
        };
        let cut = |goal: String| if bounded { format!("({goal}) \\/ Cut(state)") } else { goal };
        let check = |formula: String, temporal: bool, test: Test| Check {
            formula,
            ..Check::new(name, name.clone(), temporal, true, Failure::Message(violated.clone()), Verdict::Violated, test)
        };
        let not = |test: &Expression| Expression::Not(Box::new(test.clone()));
        let first = checks.len();
        match &rule.kind {
            Kind::Always(test) => checks.push(check(expression(test)?, false, Test::Always(test.clone()))),
            Kind::Never(test) => checks.push(check(format!("~({})", expression(test)?), false, Test::Always(not(test)))),
            Kind::When { condition: test, then } => {
                let condition = expression(test)?;
                let implies = Expression::Implies(Box::new(test.clone()), Box::new(then.clone()));
                checks.push(check(format!("({condition}) => ({})", expression(then)?), false, Test::Always(implies)));
                checks.push(applies(condition, test, false));
            }
            Kind::Eventually(test) => {
                let formula = expression(test)?;
                checks.push(check(format!("<>({})", cut(formula.clone())), true, Test::Eventually(test.clone())));
                checks.extend(bounded.then(|| goal(formula, test)));
            }
            Kind::LeadsTo { from: source, to: target } => {
                let (from, to) = (expression(source)?, expression(target)?);
                checks.push(check(format!("({from}) ~> ({})", cut(to.clone())), true, Test::LeadsTo(source.clone(), target.clone())));
                checks.push(applies(from, source, bounded));
                checks.extend(bounded.then(|| goal(to, target)));
            }
            Kind::Reachable(test) => checks.push(Check {
                formula: format!("~({})", expression(test)?),
                ..Check::new(
                    name,
                    name.clone(),
                    false,
                    false,
                    Failure::Reachable(names.undelivered.clone()),
                    Verdict::Violated,
                    Test::Exists { test: test.clone(), uncut: false },
                )
            }),
            Kind::Step { from: source, to } => {
                let from = expression(source)?;
                let formula = format!("[][({from}) /\\ ~Runtime!Holds(batch', {{\"lost\"}}) => ({})'{STEP_END}", expression(to)?);
                checks.push(check(formula, true, Test::Step(source.clone(), to.clone())));
                checks.push(applies(from, source, false));
            }
        }
        let counted = names.received.take();
        let logged = names.logged.take();
        let queried = names.queried.take();
        for check in &mut checks[first..] {
            check.counted.clone_from(&counted);
            check.queried.clone_from(&queried);
            if !check.temporal {
                check.formula = format!("(Status = Status) /\\ ({})", check.formula);
            }
            check.logged = logged;
        }
    }

    Ok(checks)
}

pub fn standard(names: &Names, bounded: bool, cancellable: bool) -> Vec<Check> {
    let finished = format!("({FINISHED})");
    let goal = if bounded { format!("{finished} \\/ Cut(state)") } else { finished.clone() };
    let check = |name: String, formula: String, temporal: bool, holds: bool, failure: Failure, test: Test| Check {
        formula,
        ..Check::new(&name, name.clone(), temporal, holds, failure, Verdict::Violated, test)
    };
    let at_the_end = |test: Expression| Test::Always(Expression::Not(Box::new(Expression::And(vec![Expression::Finished, test]))));
    let mut checks = vec![
        check("StandardCanFinish".into(), format!("~{finished}"), false, false, Failure::CanFinish, Test::Exists { test: Expression::Finished, uncut: false }),
        check(
            "StandardFinishes".into(),
            format!("([]<>~CanDeliver \\/ []<><<HasDelivered>>_(DeliveryProgress(state))) => (<>({goal}) \\/ <>[]WaitsForAMessage)"),
            true,
            true,
            Failure::Message("A run of the workflow does not finish when each signal and update of the world arrives.".into()),
            Test::Finishes,
        ),
        check(
            "StandardNoOpenOperationAtTheEnd".into(),
            format!("~({finished} /\\ {})", exists(LEFT_OPEN)),
            false,
            true,
            Failure::Message("A run finishes with an open operation.".into()),
            at_the_end(Expression::OpenOperation),
        ),
        check(
            NO_PHP_ERROR.into(),
            "Status /= \"stuck\" /\\ state.phpError = Null".into(),
            false,
            true,
            Failure::Message("PHP raises an error in the workflow code.".into()),
            Test::Always(Expression::Not(Box::new(Expression::Or(vec![Expression::Status("stuck".into()), Expression::PhpError])))),
        ),
        check(
            "StandardHandlersFinishAtTheEnd".into(),
            format!("~({finished} /\\ HandlersAreInterrupted(state))"),
            false,
            true,
            Failure::Message("A run finishes while a handler is still running.".into()),
            at_the_end(Expression::HandlerRunning),
        ),
    ];
    if cancellable {
        checks.push(check(
            FINISHES_AFTER_CANCEL.into(),
            format!("state.cancelRequested ~> ({goal})"),
            true,
            true,
            Failure::Message("A run of the workflow does not finish after a cancellation request.".into()),
            Test::LeadsTo(Expression::CancelRequested, Expression::Finished),
        ));
    }
    for (number, operation) in names.operations.iter().flatten().enumerate() {
        let started = exists(&format!("state.operations[id].name = {}", tla::string(operation)));
        checks.push(Check {
            definition: format!("StandardStarts{}", number + 1),
            ..check(
                format!("StandardStarts_{operation}"),
                format!("~{started}"),
                false,
                false,
                Failure::Starts((*operation).into()),
                Test::Exists { test: Expression::Started(Call::from(*operation)), uncut: false },
            )
        });
    }

    checks
}

pub fn awaits() -> Check {
    let name = "StandardAwaitsAreYielded";

    Check {
        formula: "~(Status \\in {\"completed\", \"continued\"} /\\ \\E i \\in DOMAIN state.awaits : ~Runtime!IsYielded(state, state.awaits[i].promise))".into(),
        ..Check::new(
            name,
            name.into(),
            false,
            true,
            Failure::Message("A run finishes, but no code waits for the promise of Workflow::await() or Workflow::awaitWithTimeout().".into()),
            Verdict::Violated,
            Test::Always(Expression::Not(Box::new(Expression::Finished))),
        )
    }
}

pub fn stops(chooses: bool) -> Check {
    let runs = if chooses { "LET runs == Runtime!Runs(state, <<message>>) IN {runs[i] : i \\in DOMAIN runs}" } else { "{Runtime!Run(state, <<message>>)}" };
    let wakes = format!("\\E message \\in Signals \\cup Updates : \\E after \\in ({runs}) : after.status /= \"running\" \\/ Runtime!Replies(after) /= {{}}");

    Check {
        formula: format!("Status /= \"stuck\" /\\ (Status = \"running\" /\\ ~Cut(state) /\\ ~CanServe => {wakes})"),
        ..Check::new(
            NEVER_STOPS,
            NEVER_STOPS.into(),
            false,
            true,
            Failure::Message("A run stops before its end.".into()),
            Verdict::Violated,
            Test::Always(Expression::Not(Box::new(Expression::Finished))),
        )
    }
}

pub fn compensations() -> Check {
    let name = "StandardCompensationsAllStart";

    Check {
        formula: format!("~({FINISHED} /\\ state.uncompensated)"),
        ..Check::new(
            name,
            name.into(),
            false,
            true,
            Failure::Message("A compensation fails, and the Saga does not start the compensations after it. Call Saga::setContinueWithError(true).".into()),
            Verdict::Violated,
            Test::Always(Expression::Not(Box::new(Expression::Finished))),
        )
    }
}

pub fn cleanup<'a>(calls: impl Iterator<Item = &'a String>) -> Check {
    let calls: Vec<_> = calls.map(|call| tla::string(call)).collect();
    let ended = Expression::And(vec![Expression::CancelRequested, Expression::Finished]);

    Check {
        formula: format!(
            "~(Status \\in {{\"failed\", \"cancelled\"}} /\\ state.rejected \\in {{{}}} /\\ Result.message = Runtime!RejectedRequest)",
            calls.join(", ")
        ),
        ..Check::new(
            CLEANUP_RUNS_AFTER_CANCEL,
            CLEANUP_RUNS_AFTER_CANCEL.into(),
            false,
            true,
            Failure::Rejected(None),
            Verdict::Violated,
            Test::Always(Expression::Not(Box::new(ended))),
        )
    }
}

pub fn queried(checks: &[Check]) -> Vec<&Call> {
    let mut unique: Vec<&Call> = vec![];
    for call in checks.iter().flat_map(|check| &check.queried) {
        if unique.iter().all(|other| label(other) != label(call)) {
            unique.push(call);
        }
    }

    unique
}

pub fn initial(checks: &[Check]) -> Option<String> {
    let counted: IndexMap<&str, &str> = checks.iter().flat_map(|check| &check.counted).map(|(label, pattern)| (label.as_str(), pattern.as_str())).collect();
    let logged = checks.iter().any(|check| check.logged);
    if counted.is_empty() && !logged {
        return None;
    }
    let patterns: Vec<String> = counted.iter().map(|(label, pattern)| format!("({} :> {pattern})", tla::string(label))).collect();
    let patterns = if patterns.is_empty() { "<<>>".to_string() } else { patterns.join(" @@ ") };

    Some(format!("Runtime!Ghost({patterns}, {})", tla::boolean(logged)))
}

pub fn is_any(value: &Value) -> bool {
    *value == serde_json::json!({ "any": true })
}

pub fn one_of(items: &[Expression]) -> Expression {
    let equals = |other: &Expression| Expression::Equals(Box::new(items[0].clone()), Box::new(other.clone()));

    Expression::Or(items.iter().skip(1).map(equals).collect())
}

fn fitting(arguments: Option<&Vec<Value>>, rule: &str, name: &str, origin: &[String]) -> String {
    let fitting = |arguments: &Vec<Value>| {
        let part = format!("the arguments {} of {name}", Value::Array(arguments.clone()));
        format!(" /\\ Fitting(state.operations[id].args, {}, {})", pattern(arguments), unknown(rule, &part, origin))
    };

    arguments.map_or(String::new(), fitting)
}

fn pattern(arguments: &[Value]) -> String {
    format!("[size |-> {}, fixed |-> {}]", arguments.len(), fixed(arguments))
}

fn message_pattern(call: &Call) -> String {
    let size = call.arguments.as_ref().map_or("(-1)".to_string(), |arguments| arguments.len().to_string());

    format!("[name |-> {}, size |-> {size}, fixed |-> {}]", tla::string(&call.name), fixed(call.arguments.as_deref().unwrap_or_default()))
}

fn fixed(arguments: &[Value]) -> String {
    let positions = arguments.iter().enumerate().filter(|(_, argument)| !is_any(argument));
    let fixed: Vec<String> = positions.map(|(index, argument)| format!("({} :> {})", index + 1, tla::literal(argument))).collect();

    if fixed.is_empty() { "<<>>".into() } else { fixed.join(" @@ ") }
}

pub const UNKNOWN_VALUE_ACTION: &str = "To check this rule, give the option \"engine\": \"run\".";

pub fn unknown_value(rule: &str) -> String {
    format!("The rule {rule} compares a value that the model does not know: ")
}

fn unknown(rule: &str, part: &str, origin: &[String]) -> String {
    let source = match origin {
        [] => String::new(),
        places => format!(" The value comes from {}.", places.join(" or from ")),
    };
    tla::string(&format!("{}{part}.{source} {UNKNOWN_VALUE_ACTION}", unknown_value(rule)))
}

fn exists(test: &str) -> String {
    format!("(\\E id \\in DOMAIN state.operations : {test})")
}

impl Check {
    fn new(rule: &str, name: String, temporal: bool, holds: bool, failure: Failure, verdict: Verdict, test: Test) -> Self {
        Self {
            rule: rule.into(),
            definition: name.clone(),
            name,
            formula: String::new(),
            temporal,
            holds,
            failure,
            verdict,
            counted: vec![],
            logged: false,
            queried: vec![],
            test,
        }
    }

    pub fn without_a_guess(&self) -> String {
        match self.formula.strip_prefix("[][").and_then(|text| text.strip_suffix(STEP_END)).filter(|_| matches!(self.test, Test::Step(..))) {
            Some(step) => format!("[][state'.guessed \\/ ({step}){STEP_END}"),
            None => or_guessed(&self.definition, self.temporal),
        }
    }
}

impl Names<'_> {
    fn origin(&self, key: &str) -> &[String] {
        self.origins.and_then(|origins| origins.get(key)).map_or(&[], Vec::as_slice)
    }

    fn value_origin(&self, expression: &Expression) -> &[String] {
        match expression {
            Expression::Property(path) => path.first().map_or(&[], |name| self.origin(&format!("{PROPERTY_ORIGIN}{name}"))),
            Expression::Result(_) => self.origin(RESULT_ORIGIN),
            _ => &[],
        }
    }

    fn expression(&self, expression: &Expression, rule: &str) -> Result<String> {
        let compare = |left: &Expression, operator: &str, right: &Expression| -> Result<String> {
            let left_value = self.expression(left, rule)?;
            let right_value = self.expression(right, rule)?;
            let comparison = if operator == "=" {
                format!("Same({left_value}, {right_value})")
            } else {
                format!("(IsNumber({left_value}) /\\ IsNumber({right_value}) /\\ {left_value} {operator} {right_value})")
            };
            let side_unknown = |side: &Expression| unknown(rule, &serde_json::json!(side).to_string(), self.value_origin(side));
            let (left_unknown, right_unknown) = (side_unknown(left), side_unknown(right));
            let comparison = format!("(Known({left_value}, {left_unknown}) /\\ Known({right_value}, {right_unknown}) /\\ {comparison})");
            let guards = [left, right]
                .into_iter()
                .filter_map(|side| self.located(side, rule).transpose())
                .map(|set| set.map(|set| format!("{set} /= {{}}")))
                .collect::<Result<Vec<_>>>()?;
            Ok(if guards.is_empty() { comparison } else { format!("({} /\\ {comparison})", guards.join(" /\\ ")) })
        };
        let list = |items: &[Expression], operator: &str, empty: &str| -> Result<String> {
            let items = items.iter().map(|item| self.expression(item, rule)).collect::<Result<Vec<_>>>()?;
            Ok(if items.is_empty() { empty.into() } else { format!("({})", items.join(&format!(" {operator} "))) })
        };

        match expression {
            Expression::Status(status) if STATUSES.contains(&status.as_str()) => Ok(format!("Status = {}", tla::string(status))),
            Expression::Status(status) => Err(Error::Project(format!("The status {status} does not exist."))),
            Expression::Finished => Ok(format!("({FINISHED})")),
            Expression::Started(call) => self.operation(call, rule, None),
            Expression::Completed(call) => self.operation(call, rule, Some("state.operations[id].status = \"completed\"")),
            Expression::Failed(call) => self.operation(call, rule, Some("state.operations[id].status = \"failed\"")),
            Expression::Cancelled(call) => self.operation(call, rule, Some("state.operations[id].cancelled")),
            Expression::Executed(call) => Ok(format!("Attempts({{id \\in DOMAIN state.operations : {}}})", self.call(call, rule)?)),
            Expression::Calls(call) => Ok(format!("Cardinality({{id \\in DOMAIN state.operations : {}}})", self.call(call, rule)?)),
            Expression::SentSignals(sent) => {
                let signal = sent.signal();
                let mut tests = vec![SENT_SIGNAL.to_string(), format!("state.operations[id].name = {}", tla::string(&signal.name))];
                if let Some(child) = &signal.child {
                    tests.push(format!(
                        "\"child\" \\in DOMAIN state.operations[id] /\\ state.operations[state.operations[id].child].name = {}",
                        tla::string(child)
                    ));
                }
                if let Some(workflow) = &signal.workflow {
                    let part = format!("the ID of the external workflow of {}", signal.name);
                    let id = pattern(&[Value::String(workflow.clone())]);
                    tests.push(format!(
                        "\"workflow\" \\in DOMAIN state.operations[id] /\\ Fitting(<<state.operations[id].workflow>>, {id}, {})",
                        unknown(rule, &part, &[])
                    ));
                }
                Ok(format!(
                    "Cardinality({{id \\in DOMAIN state.operations : {}{}}})",
                    tests.join(" /\\ "),
                    fitting(signal.arguments.as_ref(), rule, &signal.name, &[])
                ))
            }
            Expression::CalledWith { name, arguments } => self.operation(&Call { name: name.clone(), arguments: Some(arguments.clone()) }, rule, None),
            Expression::Open(call) => self.operation(call, rule, Some(OPEN)),
            Expression::Received(call) if self.messages.contains(&call.name.as_str()) => {
                let label = label(call);
                self.received.borrow_mut().push((label.clone(), message_pattern(call)));
                Ok(format!("state.received[{}].count", tla::string(&label)))
            }
            Expression::Received(call) => Err(Error::missing(&format!("the rule {rule}"), "signal or update", &call.name, self.messages.clone())),
            Expression::AcceptedUpdates(call) => self.updates(call, rule, "{\"accepted\", \"completed\", \"failed\"}", None),
            Expression::RejectedUpdates(call) => self.updates(call, rule, "{\"rejected\"}", None),
            Expression::CompletedUpdates(call) => self.updates(call, rule, "{\"completed\"}", None),
            Expression::FailedUpdates(call) => self.updates(call, rule, "{\"failed\"}", None),
            Expression::UpdateResults(Returned { name, arguments, result }) => {
                self.updates(&Call { name: name.clone(), arguments: arguments.clone() }, rule, "{\"completed\"}", Some(result))
            }
            Expression::Result(_) | Expression::Property(_) | Expression::Continuation(_) | Expression::Query(_) => {
                Ok(format!("Only({})", self.located(expression, rule)?.unwrap_or_default()))
            }
            Expression::Value(value) => Ok(tla::literal(value)),
            Expression::Equals(left, right) => compare(left, "=", right),
            Expression::Less(left, right) => compare(left, "<", right),
            Expression::Greater(left, right) => compare(left, ">", right),
            Expression::Not(test) => Ok(format!("~({})", self.expression(test, rule)?)),
            Expression::And(items) => list(items, "/\\", "TRUE"),
            Expression::Or(items) => list(items, "\\/", "FALSE"),
            Expression::Implies(left, right) => Ok(format!("({} => {})", self.expression(left, rule)?, self.expression(right, rule)?)),
            Expression::OneOf(items) if !items.is_empty() => self.expression(&one_of(items), rule),
            Expression::OneOf(_) => Err(Error::Project("The expression oneOf has no value.".into())),
            Expression::OpenOperation => Ok(exists(LEFT_OPEN)),
            Expression::HandlerRunning => Ok("HandlersAreInterrupted(state)".into()),
            Expression::PhpError => Ok("state.phpError /= Null".into()),
            Expression::CancelRequested => Ok("state.cancelRequested".into()),
        }
    }

    fn located(&self, expression: &Expression, rule: &str) -> Result<Option<String>> {
        let hidden = || Error::Project(format!("The rule {rule} compares an object that the model cannot show."));
        let (mut set, path) = match expression {
            Expression::Result(path) => {
                if self.types.is_some_and(|types| types.hidden_object.get()) {
                    return Err(hidden());
                }
                ("CompletedResult".to_string(), path.as_slice())
            }
            Expression::Continuation(path) => {
                if self.types.is_some_and(|types| types.hidden_object.get()) {
                    return Err(hidden());
                }
                let Some((index, rest)) = path.split_first().filter(|(index, _)| index.parse::<usize>().is_ok_and(|number| number.to_string() == **index))
                else {
                    return Err(Error::Project("The path of a continuation starts with the index of an argument.".into()));
                };
                (format!("ContinuedArgument({index})"), rest)
            }
            Expression::Property(path) => {
                let Some((field, rest)) = path.split_first() else {
                    return Err(Error::Project("The path of a property is empty.".into()));
                };
                if !self.fields.contains(&field.as_str()) {
                    let mut fields = self.fields.clone();
                    if let Some(types) = self.classes {
                        fields.retain(|name| !types.property(self.class, name).is_ok_and(|kind| kind.is_static()));
                    }
                    return Err(Error::missing(&format!("the rule {rule}"), "property", field, fields));
                }
                self.declared(rest, field, rule)?;
                let mut value = format!("Initialized(Workflow.{})", tla::identifier(field));
                if let Some(types) = self.types {
                    let kind = types.property(self.class, field)?;
                    value = crate::compiler::Compiler::show(types, &kind.objects, &value, "state", &[], false, false).ok_or_else(hidden)?;
                }
                (format!("{{{value}}}"), rest)
            }
            Expression::Query(call) if self.queries.contains(&call.name.as_str()) => {
                self.queried.borrow_mut().push(call.clone());
                return Ok(Some(format!("state.queries[{}]", tla::string(&label(call)))));
            }
            Expression::Query(call) => return Err(Error::Project(format!("The workflow has no query {}.", call.name))),
            _ => return Ok(None),
        };
        for key in path {
            set = format!("UNION {{IF item = Opaque THEN {{Opaque}} ELSE Entries(item, {}) : item \\in {set}}}", tla::key(key));
        }
        Ok(Some(set))
    }

    fn declared(&self, path: &[String], field: &str, rule: &str) -> Result<()> {
        let Some(types) = self.classes else {
            return Ok(());
        };
        let mut objects = types.property(self.class, field).map(|kind| kind.objects).unwrap_or_default();
        for key in path {
            let Objects::One(class) = objects else {
                return Ok(());
            };
            objects = match types.property(&class, key) {
                Ok(kind) => kind.objects,
                Err(Error::Project(message)) if message == format!("The property {class}::${key} does not exist.") => {
                    let properties = types.project.properties(&class)?;
                    return Err(Error::missing(
                        &format!("the rule {rule}"),
                        "property",
                        key,
                        properties.iter().map(|property| property.name.as_str()).collect(),
                    ));
                }
                Err(_) => Objects::Unknown,
            };
        }

        Ok(())
    }

    fn operation(&self, call: &Call, rule: &str, test: Option<&str>) -> Result<String> {
        let test = test.map_or(String::new(), |test| format!(" /\\ {test}"));

        Ok(exists(&format!("{}{test}", self.call(call, rule)?)))
    }

    fn call(&self, call: &Call, rule: &str) -> Result<String> {
        let name = self.known(&call.name, rule)?;

        let origin = self.origin(&format!("{OPERATION_ORIGIN}{}", call.name));
        Ok(format!("~({SENT_SIGNAL}) /\\ state.operations[id].name = {name}{}", fitting(call.arguments.as_ref(), rule, &call.name, origin)))
    }

    fn updates(&self, call: &Call, rule: &str, statuses: &str, result: Option<&Value>) -> Result<String> {
        if !self.updates.contains(&call.name.as_str()) {
            return Err(Error::missing(&format!("the rule {rule}"), "update", &call.name, self.updates.clone()));
        }
        self.logged.set(true);
        let result = result.map_or(String::new(), |result| {
            let part = format!("the result {result} of the update {}", call.name);
            format!(" /\\ Fitting(<<state.updates[id].result>>, {}, {})", pattern(std::slice::from_ref(result)), unknown(rule, &part, &[]))
        });
        let matches = format!("Runtime!Matches(state.updates[id].message, {})", message_pattern(call));

        Ok(format!("Cardinality({{id \\in DOMAIN state.updates : state.updates[id].status \\in {statuses} /\\ {matches}{result}}})"))
    }

    fn known(&self, name: &str, rule: &str) -> Result<String> {
        self.named.borrow_mut().push((rule.into(), name.into()));
        if self.operations.as_ref().is_some_and(|operations| !operations.contains(&name)) {
            return Err(Error::missing(&format!("the rule {rule}"), "activity or child workflow", name, self.operations.clone().unwrap_or_default()));
        }

        Ok(tla::string(name))
    }
}

pub fn label(call: &Call) -> String {
    match &call.arguments {
        Some(arguments) => format!("{}{}", call.name, Value::Array(arguments.clone())),
        None => call.name.clone(),
    }
}

impl Test {
    pub fn atoms(&self) -> Vec<&Expression> {
        let mut atoms = vec![];
        match self {
            Self::Always(test) | Self::Eventually(test) | Self::Exists { test, .. } => test.atoms(&mut atoms),
            Self::LeadsTo(from, to) | Self::Step(from, to) => {
                from.atoms(&mut atoms);
                to.atoms(&mut atoms);
            }
            Self::Finishes => {}
        }
        let mut unique: Vec<&Expression> = vec![];
        for atom in atoms {
            if unique.iter().all(|other| describe(other) != describe(atom)) {
                unique.push(atom);
            }
        }

        unique
    }

    pub fn unreached(&self) -> Option<Value> {
        match self {
            Self::Exists { test, .. } | Self::Eventually(test) | Self::LeadsTo(_, test) => serde_json::to_value(test).ok(),
            _ => None,
        }
    }
}

impl Expression {
    fn atoms<'a>(&'a self, atoms: &mut Vec<&'a Expression>) {
        match self {
            Self::Equals(left, right) | Self::Less(left, right) | Self::Greater(left, right) | Self::Implies(left, right) => {
                left.atoms(atoms);
                right.atoms(atoms);
            }
            Self::Not(test) => test.atoms(atoms),
            Self::And(items) | Self::Or(items) | Self::OneOf(items) => items.iter().for_each(|item| item.atoms(atoms)),
            Self::Value(_) => {}
            atom => atoms.push(atom),
        }
    }
}

pub fn describe(atom: &Expression) -> String {
    let call = |word: &str, call: &Call| match &call.arguments {
        Some(arguments) => format!("{word}({}, {})", call.name, Value::Array(arguments.clone())),
        None => format!("{word}({})", call.name),
    };
    match atom {
        Expression::Status(_) => "status".into(),
        Expression::Finished => "finished".into(),
        Expression::Started(item) => call("started", item),
        Expression::Completed(item) => call("completed", item),
        Expression::Failed(item) => call("failed", item),
        Expression::Cancelled(item) => call("cancelled", item),
        Expression::Executed(item) => call("executed", item),
        Expression::Calls(item) => call("calls", item),
        Expression::SentSignals(sent) => {
            let signal = sent.signal();
            let arguments = signal.arguments.map(|arguments| Value::Array(arguments).to_string());
            let parts = [
                Some(signal.name),
                arguments,
                signal.child.map(|child| format!("child {child}")),
                signal.workflow.map(|workflow| format!("workflow {workflow}")),
            ];
            format!("sentSignals({})", parts.into_iter().flatten().collect::<Vec<_>>().join(", "))
        }
        Expression::Open(item) => call("open", item),
        Expression::Received(item) => call("received", item),
        Expression::AcceptedUpdates(item) => call("acceptedUpdates", item),
        Expression::RejectedUpdates(item) => call("rejectedUpdates", item),
        Expression::CompletedUpdates(item) => call("completedUpdates", item),
        Expression::FailedUpdates(item) => call("failedUpdates", item),
        Expression::CalledWith { name, arguments } => call("calledWith", &Call { name: name.clone(), arguments: Some(arguments.clone()) }),
        Expression::UpdateResults(Returned { name, arguments: Some(arguments), result }) => {
            format!("updateResults({name}, {}, {result})", Value::Array(arguments.clone()))
        }
        Expression::UpdateResults(Returned { name, arguments: None, result }) => format!("updateResults({name}, {result})"),
        Expression::Result(path) => [&["result".to_string()], path.as_slice()].concat().join("."),
        Expression::Property(path) => path.join("."),
        Expression::Continuation(path) => [&["continuation".to_string()], path.as_slice()].concat().join("."),
        Expression::Query(item) => call("query", item),
        Expression::OpenOperation => "open operation".into(),
        Expression::HandlerRunning => "running handler".into(),
        Expression::PhpError => "PHP error".into(),
        Expression::CancelRequested => "cancellation request".into(),
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}
