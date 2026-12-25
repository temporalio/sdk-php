use crate::baseline::{read, write};
use crate::check::{Answers, Check};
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

pub fn run(
    folder: &Path,
    names: &[String],
    generates_a_baseline: bool,
) -> Result<Answer, Box<dyn Error>> {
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
    let mut entries = read(folder)?;
    let check = Check::new(&project, workflows, &infected, &texts, &entries);
    if generates_a_baseline {
        entries = check.entries();
        write(folder, &entries)?;
    }
    let answers = check.answers(entries);
    let is_green = answers
        .roots
        .iter()
        .all(|root| root.colour == Colour::Green);
    let Answers {
        by_hand, review, ..
    } = &answers;
    let errors = by_hand.incomplete.len() + review.new.len() + review.wrong.len();
    Ok(Answer {
        text: report(&check, &answers),
        is_success: is_green && errors == 0,
    })
}
