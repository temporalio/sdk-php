use super::assumed_failures::AssumedFailure;
use crate::api::failures;
use crate::api::limits::{self, Limits};
use crate::compiler::Compiler;
use crate::error::{Error, Result};
use crate::options::ModelOptions;
use crate::project::{Project, short_name};
use crate::tla;
use crate::types::{Kind, Type, Types};
use indexmap::IndexMap;
use serde_json::Value;

pub(super) type Messages = IndexMap<String, Vec<Vec<Value>>>;

pub(super) fn method<'a>(handlers: &'a [(String, String)], known: &[&str], name: &str, kind: &str) -> Result<Option<&'a str>> {
    if !known.contains(&name) {
        return Err(Error::missing(&format!("the option {kind}s"), kind, name, known.to_vec()));
    }

    Ok(handlers.iter().find(|(other, _)| other == name).map(|(_, method)| method.as_str()))
}

pub(crate) fn message(name: &str, arguments: &[Value]) -> String {
    format!("({} :> {})", tla::string(name), tla::sequence(arguments.iter().map(tla::literal)))
}

pub(super) fn events(kind: &str, messages: &Messages) -> String {
    tla::set(variants(messages).map(|(name, arguments)| tla::record(&[("event", tla::string(kind)), ("message", message(name, arguments))])))
}

pub(crate) fn variants(messages: &Messages) -> impl Iterator<Item = (&String, &Vec<Value>)> {
    messages.iter().flat_map(|(name, variants)| variants.iter().map(move |arguments| (name, arguments)))
}

pub(super) fn cases(cases: impl IntoIterator<Item = (String, String)>, other: Option<&str>) -> String {
    let mut lines: Vec<_> = cases.into_iter().map(|(condition, value)| format!("{condition} -> {value}")).collect();
    match other {
        Some(other) if lines.is_empty() => return other.into(),
        Some(other) => lines.push(format!("OTHER -> {other}")),
        None => {}
    }

    format!("CASE {}", lines.join("\n      [] "))
}

pub(super) fn errors<'a>(
    project: &Project,
    options: &ModelOptions,
    compiler: &mut Compiler,
    names: impl Iterator<Item = &'a String>,
    left_out: &[AssumedFailure],
) -> Result<Vec<(String, String)>> {
    compiler.questions.ask_of_catches(compiler.caught.values());
    let mut result = vec![];
    for name in names {
        let Some(failures) = options.operation(&options.failures, name) else { continue };
        let calls = compiler.limits.get(name).cloned().unwrap_or_else(|| vec![Limits::default()]);
        let mut worlds = vec![vec![]; calls.len()];
        for given in failures {
            for (index, limits) in calls.iter().enumerate() {
                if given.is_open() && left_out.iter().any(|failure| failure.is_of(name, index)) {
                    continue;
                }
                worlds[index].push(compiler.questions.worlds(given, limits, &|class, target| project.is_a(class, target))?);
            }
            if worlds.iter().all(|worlds| worlds.last().is_some_and(Vec::is_empty)) {
                return Err(Error::Project(failures::impossible(name, given, &calls)));
            }
        }
        for (index, worlds) in worlds.iter().enumerate() {
            result.push((call_of(name, &calls, index), tla::set(worlds.concat())));
        }
    }

    Ok(result)
}

pub(super) fn subclasses(project: &Project, compiler: &Compiler) -> Result<Vec<String>> {
    let classes = throwables(compiler);
    let mut result = vec![];
    let errors = ("PhpErrors".to_string(), "Error".to_string());
    for (name, caught) in compiler.caught.iter().chain([(&errors.0, &errors.1)]) {
        let mut names = vec![];
        for (short, class) in &classes {
            if project.decided_is_a(class, caught)? {
                names.push(tla::string(short));
            }
        }
        result.push(format!("{name} == {}", tla::set(names)));
    }

    Ok(result)
}

pub(super) fn public_enums(project: &Project, types: &Types, class: &str) -> Result<Vec<(String, String)>> {
    let mut enums = vec![];
    for property in project.properties(class)?.into_iter().filter(|property| property.is_public) {
        if let Type { kind: Kind::Enum, class: Some(enumeration), .. } = types.declared(property.hint.as_ref())? {
            enums.push((property.name, enumeration));
        }
    }

    Ok(enums)
}

pub(super) fn lost_errors(project: &Project, options: &ModelOptions, compiler: &Compiler) -> Result<Vec<(String, String)>> {
    let mut result = vec![];
    for (name, calls) in compiler.limits.iter().filter(|_| options.lost_attempts > 0) {
        for (index, limits) in calls.iter().enumerate().filter(|(_, limits)| limits.operation == limits::Operation::Activity) {
            let worlds = compiler.questions.lost_worlds(limits, &|class, target| project.is_a(class, target))?;
            result.push((call_of(name, calls, index), tla::set(worlds)));
        }
    }

    Ok(result)
}

fn call_of(name: &str, calls: &[Limits], index: usize) -> String {
    let limits = if calls.len() > 1 { format!(" /\\ limits = {index}") } else { String::new() };

    format!("name = {}{limits}", tla::string(name))
}

pub(super) fn throwables<'a>(compiler: &'a Compiler) -> IndexMap<&'a str, &'a str> {
    let failures = failures::CLASSES.iter().map(|class| (short_name(class), *class));

    compiler.throwables.iter().map(|(name, class)| (name.as_str(), class.as_str())).chain(failures).collect()
}
