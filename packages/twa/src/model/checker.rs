use super::answer::{Answer, Answers};
use super::code::{Act, Code, StepId};
use super::path::path;
use super::question::{QUESTIONS, Question};
use super::run::{Found, search};
use super::table::{Certainty, Table};
use super::tree::Workflow;
use std::collections::BTreeMap;
use std::error::Error;
use std::path::PathBuf;

pub struct Checker {
    pub program: PathBuf,
    pub largest: usize,
}

impl Checker {
    pub fn answers(&self, workflow: &Workflow) -> Result<Answers, Box<dyn Error + Send + Sync>> {
        let code = Code::of(workflow);
        let mut answers = self.search_all(&code, Certainty::Possible, QUESTIONS.to_vec())?;
        let possible = answers.iter();
        let possible = possible.filter(|(question, answer)| {
            matches!(answer, Answer::Possible(_)) && can_be_certain(&code, **question)
        });
        let possible = possible.map(|(question, _)| *question).collect();
        let certain = self.search_all(&code, Certainty::Certain, possible)?;
        let certain = certain.into_iter();
        answers.extend(certain.filter(|(_, answer)| matches!(answer, Answer::Certain(_))));
        let mut take = |question| answers.remove(&question).unwrap_or(Answer::None);
        Ok(Answers {
            lost_operation: take(Question::LostOperation),
            running_handler: take(Question::RunningHandler),
            cancelled_cleanup: take(Question::CancelledCleanup),
        })
    }

    fn search_all(
        &self,
        code: &Code,
        certainty: Certainty,
        mut questions: Vec<Question>,
    ) -> Result<BTreeMap<Question, Answer>, Box<dyn Error + Send + Sync>> {
        let table = Table::of(code, certainty);
        let mut answers = BTreeMap::new();
        while !questions.is_empty() {
            match search(&self.program, self.largest, &table, &questions)? {
                Found::Nothing => break,
                Found::TooLarge => {
                    answers.extend(
                        questions
                            .iter()
                            .map(|question| (*question, Answer::TooLarge)),
                    );
                    break;
                }
                Found::Error(question, moments) => {
                    let path = path(&table, question, &moments);
                    let answer = match certainty {
                        Certainty::Possible => Answer::Possible(path),
                        Certainty::Certain => Answer::Certain(path),
                    };
                    answers.insert(question, answer);
                    questions.retain(|other| *other != question);
                }
            }
        }
        Ok(answers)
    }
}

fn can_be_certain(code: &Code, question: Question) -> bool {
    let is_unknown = |step: StepId| matches!(code.steps[step].act, Act::WaitForUnknown);
    question != Question::LostOperation || !code.reachable().into_iter().any(is_unknown)
}
