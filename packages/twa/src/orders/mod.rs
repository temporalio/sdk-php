mod report;
mod words;

pub use report::report;

use crate::graph::Colour;
use crate::model::{Answer, Answers, Checker};
use crate::php::Project;
use crate::temporal::steps::{Model, Reach, Roots, model, roots};
use rayon::ThreadPoolBuilder;
use rayon::prelude::*;
use std::error::Error;
use std::path::Path;

const LARGEST: usize = 200_000;
const STACK_FOR_DEEP_CALLS: usize = 64 << 20;

pub struct Order<'p> {
    pub name: &'p str,
    pub model: Model,
    pub answers: Answers,
}

impl Order<'_> {
    pub fn colour(&self) -> Colour {
        let answers = self.answers();
        let is_certain = |answer: &&Answer| matches!(answer, Answer::Certain(_));
        if answers.iter().any(is_certain) {
            Colour::Red
        } else if !self.model.not_known.is_empty() {
            Colour::NotKnown
        } else if answers.iter().any(|answer| **answer != Answer::None) {
            Colour::PossiblyRed
        } else {
            Colour::Green
        }
    }

    pub fn answers(&self) -> [&Answer; 3] {
        let answers = &self.answers;
        [
            &answers.lost_operation,
            &answers.running_handler,
            &answers.cancelled_cleanup,
        ]
    }
}

pub fn orders<'p>(
    project: &'p Project,
    program: &Path,
) -> Result<Vec<Order<'p>>, Box<dyn Error + Send + Sync>> {
    let checker = Checker {
        program: program.to_path_buf(),
        largest: LARGEST,
    };
    let reach = Reach::of(project);
    let order = |roots: &Roots| {
        let model = model(project, &reach, roots);
        let answers = checker.answers(&model.workflow)?;
        Ok(Order {
            name: &project.graph.function(roots.method).name,
            model,
            answers,
        })
    };
    let pool = ThreadPoolBuilder::new()
        .stack_size(STACK_FOR_DEEP_CALLS)
        .build()?;
    pool.install(|| roots(project).par_iter().map(order).collect())
}
