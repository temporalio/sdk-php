use crate::ast::At;
use std::cell::Cell;
use std::fmt;
use std::path::Path;

pub const MAX_NESTING: usize = 500;
const JSON_NESTING: usize = 127;
const JSON_NESTING_ERROR: &str = "recursion limit exceeded";

thread_local! {
    static NESTING: Cell<usize> = const { Cell::new(0) };
    static CATCHES: Cell<bool> = const { Cell::new(false) };
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    Unsupported { reason: String, file: String, line: u32, action: String },
    Project(String),
    Check(String),
}

pub enum Action<'a> {
    None,
    Give(&'a str),
    Change(&'a str),
    Do(&'a str),
}

pub const ACTIVITY_STUB: Action = Action::Change("an activity stub from Workflow::newActivityStub()");
pub const INSTALL: Action =
    Action::Do("Run composer install so that vendor/composer/installed.json lists its package, or add its source to autoload in composer.json");
pub const DECLARE_RETURN: Action = Action::Do("Declare a return type that names the class of the value");
pub const CANNOT_CHECK: Action = Action::Do("The tool cannot check this construct yet");
pub const SHORTER_NESTING: Action = Action::Change("a variable or a method for a part of the code");
pub const NO_RESULT: Action = Action::Do("Give the option \"results\" for the operation");
pub const UNTYPED_RESULT: Action = Action::Do("Declare the return type of the operation, or give the option \"results\" for it");

pub type Result<T> = std::result::Result<T, Error>;

impl Action<'_> {
    pub fn text(&self) -> String {
        match self {
            Self::None => String::new(),
            Self::Give(shape) => format!("Give the option {shape}."),
            Self::Change(construct) => format!("Write {construct} in its place, because the tool reads that construct."),
            Self::Do(text) => format!("{text}."),
        }
    }
}

impl Error {
    pub fn outside(self, inner: &str, at: &At) -> Self {
        match self {
            Self::Unsupported { reason, file, action, .. } if file == inner => Self::Unsupported { reason, file: file_name(at), line: at.line, action },
            other => other,
        }
    }

    pub(crate) fn missing(source: &str, kind: &str, name: &str, mut names: Vec<&str>) -> Self {
        names.sort_unstable();
        names.dedup();
        let mut message = format!("The workflow has no {kind} {name} in {source}.");
        match nearest(name, &names) {
            Some(other) => message.push_str(&format!(" Change {name} to {other}.")),
            None => message.push_str(&format!(" Change or remove {name}.")),
        }
        if (1..=6).contains(&names.len()) {
            message.push_str(&format!(" Available names: {}.", names.join(", ")));
        }
        Self::Project(message)
    }

    pub(crate) fn with_slashes(name: &str) -> Self {
        Self::Project(format!("The class name {name} contains forward slashes. Write it with backslashes: {}.", name.replace('/', "\\")))
    }

    pub(crate) fn absent_class(name: &str, workflows: &[&str]) -> Self {
        let mut message = format!("The class {name} does not exist.");
        match nearest(name, workflows) {
            Some(other) => message.push_str(&format!(" Change {name} to {other}.")),
            None => message.push_str(" Give the name of a workflow class."),
        }
        if (1..=6).contains(&workflows.len()) {
            message.push_str(&format!(" Workflow classes: {}.", workflows.join(", ")));
        }
        Self::Project(message)
    }

    pub(crate) fn declared_twice(class: &str, files: &[String]) -> Self {
        Self::Project(format!("The class {class} is declared in {}. Keep one declaration.", files.join(" and in ")))
    }

    pub fn at(at: &At, reason: impl Into<String>) -> Self {
        Self::refused(at, reason, &Action::None)
    }

    pub fn nested(at: &At) -> Self {
        Self::refused(at, format!("The code is nested deeper than {MAX_NESTING} levels"), &SHORTER_NESTING)
    }

    pub fn refused(at: &At, reason: impl Into<String>, action: &Action) -> Self {
        Self::Unsupported { reason: reason.into(), file: file_name(at), line: at.line, action: action.text() }
    }
}

fn file_name(at: &At) -> String {
    at.file.rsplit('/').next().unwrap_or_default().to_string()
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported { reason, file, line, action } if action.is_empty() => write!(formatter, "{reason} in {file}:{line}."),
            Self::Unsupported { reason, file, line, action } => write!(formatter, "{reason} in {file}:{line}. {action}"),
            Self::Project(reason) | Self::Check(reason) => formatter.write_str(reason),
        }
    }
}

impl std::error::Error for Error {}

fn nearest<'a>(name: &str, names: &[&'a str]) -> Option<&'a str> {
    let closest = names.iter().filter(|other| other.len().abs_diff(name.len()) <= 2).map(|other| (crate::options::distance(name, other), *other)).min();
    closest.filter(|(distance, _)| *distance <= 2).map(|(_, other)| other)
}

pub(crate) fn nested_json(error: &serde_json::Error, file: &str) -> Option<Error> {
    error.to_string().starts_with(JSON_NESTING_ERROR).then(|| {
        Error::Project(format!(
            "{file} nests JSON values deeper than {JSON_NESTING} levels at line {}, column {}. Use at most {JSON_NESTING} levels.",
            error.line(),
            error.column()
        ))
    })
}

pub fn read_file(path: &Path) -> Result<Vec<u8>> {
    std::fs::read(path).map_err(|error| {
        let mut message = format!("The tool cannot read the file {}: {error}.", path.display());
        if path.is_relative()
            && let Ok(directory) = std::env::current_dir()
        {
            message.push_str(&format!(" The tool reads a relative path from the directory {}.", directory.display()));
        }
        message.push_str(" Give the path of a file that exists.");
        Error::Project(message)
    })
}

pub struct Nesting;

impl Nesting {
    pub fn enter() -> Option<Self> {
        let depth = NESTING.get();
        (depth < MAX_NESTING).then(|| {
            NESTING.set(depth + 1);
            Self
        })
    }
}

impl Drop for Nesting {
    fn drop(&mut self) {
        NESTING.set(NESTING.get() - 1);
    }
}

pub(crate) fn catches() -> bool {
    CATCHES.get()
}

pub fn caught<T>(job: impl FnOnce() -> Result<T>) -> Result<T> {
    let outer = CATCHES.replace(true);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
    CATCHES.set(outer);
    result.unwrap_or_else(|panic| {
        let text = panic.downcast_ref::<&str>().map(|text| text.to_string()).or_else(|| panic.downcast_ref::<String>().cloned()).unwrap_or_default();
        Err(Error::Project(format!("The tool stops with an internal error: {text}. Report this error together with the input that causes it.")))
    })
}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self::Project(error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panic_of_a_job_is_its_error() {
        let result: Result<()> = caught(|| panic!("attempt to negate with overflow"));

        assert_eq!(
            result,
            Err(Error::Project(
                "The tool stops with an internal error: attempt to negate with overflow. Report this error together with the input that causes it.".into()
            ))
        );
    }
}
