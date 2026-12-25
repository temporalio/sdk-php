use super::Compiler;
use super::reads::Reads;
use crate::ast::{At, Expr, Node};
use crate::error::{Error, Result};
use crate::routine::Frame;
use crate::sites::Site;
use crate::tla;
use crate::types::{Environment, Kind};
use std::rc::Rc;

const SHARED: usize = usize::MAX;
pub const AT_MOST: &str = "The model runs at most";

pub(crate) struct Missing {
    pub(crate) give: String,
    pub(crate) site: Option<Site>,
}

pub(super) struct Answer {
    pub(super) name: String,
    pub(super) reads: Reads,
}

pub(crate) struct Guess {
    pub(super) key: Option<String>,
    pub(super) text: String,
}

pub(super) struct Question<'e> {
    pub(super) text: String,
    pub(super) parts: Vec<&'e Expr>,
    pub(super) normal: Option<String>,
    pub(super) lasts: bool,
}

impl<'a> Compiler<'a> {
    pub(super) fn guess(&mut self, question: &Question, frame: &Rc<Frame>, at: &At) -> Result<String> {
        if self.pure {
            return self.guess_in_condition(question, frame, at);
        }
        self.chooses = true;
        let reads = if question.lasts { self.reads(&question.parts, frame)?.filter(|reads| !self.spinning || reads.task) } else { None };
        let key = reads.map(|reads| self.answer(&question.text, reads, frame));
        let is_known = question.normal.as_ref().map_or(tla::boolean(false).into(), |normal| format!("{normal} /= Opaque"));
        let mut answers: Vec<(String, String)> = question.normal.iter().map(|normal| (format!("{normal} /= Opaque"), normal.clone())).collect();
        if let Some(key) = &key {
            let remembered = format!("{}.remembered", self.state());
            answers.push((format!("{key} \\in DOMAIN {remembered}"), format!("{remembered}[{key}]")));
        }
        if self.looping {
            let rounds = self.rounds.take().unwrap_or_else(|| self.new_rounds(frame));
            self.store(&rounds.asked, &format!("({} \\/ ~({}))", self.load(&rounds.asked), is_known), at)?;
            self.rounds = Some(rounds);
        }
        let next = self.next(frame, at);
        let into = self.slot(frame, "guess");
        let mut fields = vec![
            ("known", tests(&answers)),
            ("answer", answers.iter().rev().fold(tla::boolean(false).into(), |other, (test, answer)| format!("(IF {test} THEN {answer} ELSE {other})"))),
            ("next", tla::string(&next)),
            ("into", tla::string(&tla::identifier(&into.slot))),
            ("place", self.choice_place(&question.text, &self.missing_option(&question.parts, &frame.environment)?, at)),
        ];
        fields.extend(key.map(|key| ("key", key)));
        self.finish("choose", fields, &[&next], &next, at)?;

        Ok(self.load(&into))
    }

    fn guess_in_condition(&mut self, question: &Question, frame: &Rc<Frame>, at: &At) -> Result<String> {
        if self.guesses.is_none() {
            return Err(self.unknown_condition(question.parts[0], &frame.environment)?);
        }
        let text = &question.text;
        let reads = if question.lasts { self.reads(&question.parts, frame)? } else { None };
        let key = reads.as_ref().map(|reads| format!("{text} {}", reads.captured.join(" ")));
        let same = self.guesses.as_ref().and_then(|guesses| guesses.iter().position(|guess| key.is_some() && guess.key == key));
        let position = if let Some(index) = same {
            index + 1
        } else {
            let is_shared = reads.as_ref().is_some_and(|reads| reads.captured.is_empty());
            let lasts = is_shared || self.decides && reads.is_some();
            let task = reads.as_ref().is_some_and(|reads| reads.task);
            let answer = match reads {
                Some(reads) if is_shared => self.shared_answer(text, reads, frame),
                reads => self.new_answer((SHARED, format!("{text} {}", self.answers.len())), reads.unwrap_or_default()),
            };
            let guess = tla::record(&[
                ("name", tla::string(&answer)),
                ("shared", tla::boolean(is_shared).into()),
                ("lasts", tla::boolean(lasts).into()),
                ("task", tla::boolean(task).into()),
                ("place", self.choice_place(text, &self.missing_option(&question.parts, &frame.environment)?, at)),
            ]);
            let guesses = self.guesses.get_or_insert_default();
            guesses.push(Guess { key, text: guess });
            guesses.len()
        };

        Ok(match &question.normal {
            Some(normal) => format!("(IF {normal} /= Opaque THEN {normal} ELSE guess[{position}])"),
            None => format!("guess[{position}]"),
        })
    }

    pub(super) fn answer(&mut self, text: &str, reads: Reads, frame: &Frame) -> String {
        let task = tla::boolean(reads.task);
        if reads.variables.is_empty() {
            return format!("<<0, {}, {task}>>", tla::string(&self.shared_answer(text, reads, frame)));
        }
        let key = (frame.routine, format!("{text} {}", reads.variables.join(" ")));

        format!("<<c, {}, {task}>>", tla::string(&self.new_answer(key, reads)))
    }

    fn shared_answer(&mut self, text: &str, reads: Reads, frame: &Frame) -> String {
        self.new_answer((SHARED, format!("{} {text}", frame.environment.scope)), reads)
    }

    fn new_answer(&mut self, key: (usize, String), reads: Reads) -> String {
        let name = format!("answer{}", self.answers.len() + 1);

        self.answers.entry(key).or_insert(Answer { name, reads }).name.clone()
    }

    pub(crate) fn choice_place(&mut self, text: &str, missing: &Missing, at: &At) -> String {
        let at = self.shown(at).clone();
        let place = format!("<<{}, {}, {}>>", tla::string(&at.file), at.line, tla::string(text));
        if let Some(sites) = &mut self.sites {
            sites.note(place, missing.site.clone());
        }

        tla::record(&[("condition", tla::string(text)), ("file", tla::string(&at.file)), ("line", at.line.to_string()), ("give", tla::string(&missing.give))])
    }

    pub(crate) fn missing_option(&self, expressions: &[&Expr], environment: &Rc<Environment>) -> Result<Missing> {
        Ok(Missing { give: self.option_to_give(expressions, environment)?, site: self.site_of(expressions, environment) })
    }

    fn option_to_give(&self, expressions: &[&Expr], environment: &Rc<Environment>) -> Result<String> {
        let mut parts = vec![];
        for expression in expressions {
            expression.walk(&mut |part| parts.push(part));
        }
        for part in parts {
            if let Some(name) = self.types.operation_name(part, environment)? {
                return Ok(format!("the option \"results\": {{{}: [<result>]}}", tla::string(&name)));
            }
            if let Node::Variable(name) = &part.node
                && self
                    .main
                    .as_ref()
                    .is_some_and(|main| Rc::ptr_eq(main, &environment.function) && main.parameters.iter().any(|parameter| parameter.name == *name))
            {
                return Ok(format!("the option \"arguments\" with a value of ${name}"));
            }
        }

        Ok("the option \"arguments\", \"results\", \"signals\" or \"updates\" that sets this data".into())
    }

    fn unknown_condition(&self, expression: &Expr, environment: &Rc<Environment>) -> Result<Error> {
        Ok(match self.types.opaque_source(expression, environment)? {
            Some((origin, action)) => Error::refused(&expression.at, format!("The condition uses a value that the model does not know from {origin}"), &action),
            None => Error::at(&expression.at, format!("The condition uses the type {}", Kind::Opaque)),
        })
    }

    pub(super) fn has_unknown<'e>(&self, expressions: impl IntoIterator<Item = &'e Expr>, frame: &Rc<Frame>) -> Result<bool> {
        for expression in expressions {
            if self.types.of(expression, &frame.environment)?.is_opaque() {
                return Ok(true);
            }
        }

        Ok(false)
    }

    pub(crate) fn site_of(&self, expressions: &[&Expr], environment: &Rc<Environment>) -> Option<Site> {
        self.sites.as_ref().map(|_| Site::new(expressions, environment))
    }
}

fn tests(answers: &[(String, String)]) -> String {
    match answers {
        [] => tla::boolean(false).into(),
        answers => answers.iter().map(|(test, _)| test.as_str()).collect::<Vec<_>>().join(" \\/ "),
    }
}
