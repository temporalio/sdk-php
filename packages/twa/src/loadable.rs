use crate::ast::{Class, ClassKind, Function, Hint};
use crate::error::{Action, Error, Result};
use crate::project::Project;
use std::rc::Rc;

const GENERATOR_TYPES: [&str; 6] = ["generator", "iterator", "traversable", "iterable", "mixed", "object"];
const SCALARS: [&str; 5] = ["int", "string", "bool", "float", "array"];
const CONSTRUCTOR: &str = "__construct";

pub fn accept_loadable(project: &Project, lineage: &[Rc<Class>]) -> Result<()> {
    for (index, class) in lineage.iter().enumerate().filter(|(_, class)| project.is_own(&class.name)) {
        for method in &class.methods {
            accept_generator(class, method)?;
            for ancestor in lineage[index + 1..].iter().filter(|ancestor| ancestor.kind != ClassKind::Trait) {
                let inherited = ancestor.methods.iter().find(|inherited| inherited.name.eq_ignore_ascii_case(&method.name) && !inherited.is_private);
                if let Some(inherited) = inherited.filter(|_| method.name != CONSTRUCTOR) {
                    accept_parameters(project, class, method, ancestor, inherited)?;
                }
            }
        }
    }

    Ok(())
}

fn accept_generator(class: &Class, method: &Function) -> Result<()> {
    let name = match &method.result {
        Some(Hint::Name(name)) => name,
        Some(Hint::Nullable(inner)) if let Hint::Name(name) = inner.as_ref() => name,
        _ => return Ok(()),
    };
    if !method.is_generator() || GENERATOR_TYPES.contains(&name.to_ascii_lowercase().as_str()) {
        return Ok(());
    }
    let reason = format!("PHP cannot load the class {}, because the method {}() contains yield and has the return type {name}", class.name, method.name);

    Err(Error::refused(&method.at, reason, &Action::Do("Declare the return type \\Generator")))
}

fn accept_parameters(project: &Project, class: &Class, method: &Function, ancestor: &Class, inherited: &Function) -> Result<()> {
    for (own, other) in method.parameters.iter().zip(&inherited.parameters) {
        if let (Some(Hint::Name(given)), Some(Hint::Name(expected))) = (&own.hint, &other.hint)
            && is_conflict(project, given, expected)?
        {
            let reason = format!(
                "PHP cannot load the class {}, because the parameter ${} of {}() has the type {given} and {} declares the type {expected}",
                class.name, own.name, method.name, ancestor.name
            );
            return Err(Error::refused(&own.at, reason, &Action::Do("Declare the same parameter type, or import the class with use")));
        }
    }

    Ok(())
}

fn is_conflict(project: &Project, given: &str, expected: &str) -> Result<bool> {
    let is_scalar = |name: &str| SCALARS.contains(&name.to_ascii_lowercase().as_str());
    let is_absent = |name: &str| Ok::<_, Error>(name.contains('\\') && project.find(name)?.is_none());
    if given.eq_ignore_ascii_case(expected) {
        return Ok(false);
    }

    Ok(match (is_scalar(given), is_scalar(expected)) {
        (true, true) => true,
        (true, false) => expected.contains('\\'),
        (false, true) => given.contains('\\'),
        (false, false) => expected.contains('\\') && is_absent(given)?,
    })
}
