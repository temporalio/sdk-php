use super::functions::Functions;
use super::reason::{DATE, UNPACKED};
use super::written::{Date, State, Written};
use crate::graph::{FunctionId, Reason, Target};
use foldhash::HashMap;

const DATE_POSITION: usize = 0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CleanWith {
    pub argument: Option<usize>,
    pub absolute_date: bool,
}

enum Answer {
    Clean,
    Infected,
    NotKnown(Reason),
}

impl CleanWith {
    fn answer(self, written: &Written) -> Answer {
        match self.argument.map(|position| written.state(position)) {
            Some(State::Given) => return Answer::Clean,
            Some(State::NotKnown) => return Answer::NotKnown(UNPACKED),
            Some(State::Absent) | None => {}
        }
        if !self.absolute_date {
            return Answer::Infected;
        }
        match written.date {
            Some(Date::Absolute) => Answer::Clean,
            Some(Date::NotKnown) => Answer::NotKnown(DATE),
            None if written.state(DATE_POSITION) == State::NotKnown => Answer::NotKnown(UNPACKED),
            Some(Date::Relative) | None => Answer::Infected,
        }
    }
}

pub struct CleanCalls(HashMap<FunctionId, CleanWith>);

impl CleanCalls {
    pub fn new(functions: &Functions, clean_with: fn(&str) -> Option<CleanWith>) -> Self {
        let native = functions.native_names();
        let rules = native.filter_map(|(id, name)| Some((id, clean_with(name)?)));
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
