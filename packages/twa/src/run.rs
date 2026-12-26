use crate::baseline::{read, write};
use crate::check::{Answers, Check};
use crate::graph::Colour;
use crate::orders::{self, Order, orders};
use crate::program::Program;
use crate::report::report;
use crate::temporal::go::is_go;
use crate::temporal::{program, project};
use std::error::Error;
use std::path::Path;

#[derive(Debug, PartialEq, Eq)]
pub struct Answer {
    pub text: String,
    pub is_success: bool,
}

pub fn run(
    folder: &Path,
    generates_a_baseline: bool,
) -> Result<Answer, Box<dyn Error + Send + Sync>> {
    check(folder, &program(folder)?, generates_a_baseline)
}

pub fn run_model(folder: &Path, program: &Path) -> Result<Answer, Box<dyn Error + Send + Sync>> {
    if is_go(folder) {
        return Err("twa model reads only PHP projects".into());
    }
    let (project, texts) = project(folder)?;
    let orders = orders(&project, program)?;
    if orders.is_empty() {
        return Ok(without_workflows());
    }
    let is_green = |order: &Order| order.colour() == Colour::Green;
    Ok(Answer {
        text: orders::report(&orders, &texts),
        is_success: orders.iter().all(is_green),
    })
}

fn without_workflows() -> Answer {
    Answer {
        text: "The project has no workflows.\n".to_string(),
        is_success: true,
    }
}

pub fn check(
    folder: &Path,
    program: &Program,
    generates_a_baseline: bool,
) -> Result<Answer, Box<dyn Error + Send + Sync>> {
    if program.workflows.count == 0 {
        return Ok(without_workflows());
    }
    let mut entries = read(folder)?;
    let check = Check::new(program, &entries);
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
