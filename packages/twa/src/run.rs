use crate::check::Check;
use crate::graph::Colour;
use crate::php::{Project, sources};
use crate::report::report;
use crate::temporal::{BORDERS, workflows};
use crate::texts::Texts;
use std::error::Error;
use std::path::Path;

#[derive(Debug, PartialEq, Eq)]
pub struct Answer {
    pub text: String,
    pub is_success: bool,
}

pub fn run(folder: &Path, names: &[String]) -> Result<Answer, Box<dyn Error>> {
    let sources = sources(folder)?;
    let texts = Texts::of(&sources);
    let project = Project::read(sources, BORDERS)?;
    let find = |name: &String| {
        project
            .find(name)
            .ok_or(format!("the project has no function {name}"))
    };
    let infected = names.iter().map(find).collect::<Result<Vec<_>, _>>()?;
    let infected: Vec<_> = infected
        .into_iter()
        .flat_map(|function| project.rows_of(function))
        .collect();
    let workflows = workflows(&project);
    if workflows.count == 0 {
        return Ok(Answer {
            text: "The project has no workflows.\n".to_string(),
            is_success: true,
        });
    }
    let check = Check::new(&project, &workflows, &infected, &texts);
    let mut roots = check.roots.iter();
    Ok(Answer {
        text: report(&check),
        is_success: roots.all(|root| root.colour == Colour::Green),
    })
}
