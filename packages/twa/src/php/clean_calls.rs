use super::borders::Borders;
use super::functions::Functions;
use super::reason::{DATE, FORMAT, UNPACKED};
use super::written::{Content, Written};
use crate::graph::{FunctionId, Reason, Target};
use foldhash::HashMap;

const TEXT_POSITION: usize = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CleanWith {
    Argument(usize),
    Date(usize),
    AbsoluteText,
    AbsoluteTextOrArgument(usize),
    CompleteFormat,
    NotKnown(Reason),
}

enum Answer {
    Clean,
    Infected,
    NotKnown(Reason),
}

impl CleanWith {
    fn answer(self, written: &Written) -> Answer {
        match self {
            Self::Argument(position) => argument(written.content(position)),
            Self::Date(position) => date(written.content(position)),
            Self::AbsoluteText => text(written.content(TEXT_POSITION)),
            Self::AbsoluteTextOrArgument(position) => match argument(written.content(position)) {
                Answer::Infected => text(written.content(TEXT_POSITION)),
                answer => answer,
            },
            Self::CompleteFormat => format(written.content(TEXT_POSITION)),
            Self::NotKnown(reason) => Answer::NotKnown(reason),
        }
    }
}

fn argument(content: Content) -> Answer {
    match content {
        Content::Absent => Answer::Infected,
        Content::Unpacked => Answer::NotKnown(UNPACKED),
        _ => Answer::Clean,
    }
}

fn date(content: Content) -> Answer {
    match content {
        Content::NoDate | Content::Number => Answer::Infected,
        Content::Text | Content::Literal { .. } => text(content),
        content => argument(content),
    }
}

fn text(content: Content) -> Answer {
    match content {
        Content::Absent => Answer::Infected,
        Content::Unpacked => Answer::NotKnown(UNPACKED),
        Content::Date | Content::Number => Answer::Clean,
        Content::Literal { is_absolute, .. } => clean_when(is_absolute),
        Content::Text | Content::NoDate | Content::Any => Answer::NotKnown(DATE),
    }
}

fn format(content: Content) -> Answer {
    match content {
        Content::Unpacked => Answer::NotKnown(UNPACKED),
        Content::Literal { is_complete, .. } => clean_when(is_complete),
        _ => Answer::NotKnown(FORMAT),
    }
}

fn clean_when(condition: bool) -> Answer {
    if condition {
        Answer::Clean
    } else {
        Answer::Infected
    }
}

pub struct CleanCalls(HashMap<FunctionId, CleanWith>);

impl CleanCalls {
    pub fn new(functions: &Functions, borders: Borders) -> Self {
        let functions = functions.without_a_body(borders.is_closed);
        let rules = functions.filter_map(|(id, name)| Some((id, (borders.clean_with)(name)?)));
        Self(rules.collect())
    }

    pub fn examine(&self, mut target: Target, written: &Written) -> Target {
        for function in std::mem::take(&mut target.functions) {
            match self.0.get(&function).map(|rule| rule.answer(written)) {
                Some(Answer::Clean) => target.nothing = true,
                Some(Answer::NotKnown(reason)) => {
                    target.unknown = target.unknown.or(Some(reason));
                }
                Some(Answer::Infected) | None => target.functions.push(function),
            }
        }
        target
    }
}
