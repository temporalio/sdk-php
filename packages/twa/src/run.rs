use crate::baseline::{read, write};
use crate::check::{Answers, Check};
use crate::graph::{Colour, FunctionId};
use crate::php::{Project, sources};
use crate::report::report;
use crate::temporal::infected::infected;
use crate::temporal::{BORDERS, workflows};
use crate::texts::Texts;
use std::error::Error;
use std::path::Path;

#[derive(Debug, PartialEq, Eq)]
pub struct Answer {
    pub text: String,
    pub is_success: bool,
}

pub fn run(folder: &Path, generates_a_baseline: bool) -> Result<Answer, Box<dyn Error>> {
    run_with(folder, infected, generates_a_baseline)
}

pub fn run_with(
    folder: &Path,
    infected: impl FnOnce(&Project) -> Vec<FunctionId>,
    generates_a_baseline: bool,
) -> Result<Answer, Box<dyn Error>> {
    let sources = sources(folder)?;
    let texts = Texts::of(&sources);
    let project = Project::read(sources, BORDERS)?;
    let infected = infected(&project);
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
