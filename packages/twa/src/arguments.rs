use std::path::PathBuf;

const COMMAND: &str = "lint";
const JSON: &str = "--json";
const OPTION: &str = "--";
const USAGE: &str = "Usage: twa lint [--json] <project> [<workflow class>]";

pub struct Arguments {
    pub project: PathBuf,
    pub class: Option<String>,
    pub is_json: bool,
}

impl Arguments {
    pub fn of(given: impl Iterator<Item = String>) -> Result<Self, String> {
        let (options, words): (Vec<_>, Vec<_>) = given.partition(|argument| argument.starts_with(OPTION));
        let words: Vec<_> = words.iter().map(String::as_str).collect();
        let (project, class) = match words[..] {
            [COMMAND, project] => (project, None),
            [COMMAND, project, class] => (project, Some(class.into())),
            _ => return Err(USAGE.into()),
        };

        match options.iter().find(|option| *option != JSON) {
            Some(option) => Err(format!("The command {COMMAND} has no option {option}. Remove {option}.")),
            None => Ok(Self { project: project.into(), class, is_json: !options.is_empty() }),
        }
    }
}
