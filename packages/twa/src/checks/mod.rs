pub mod awaits_are_yielded;
pub mod can_finish;
pub mod cleanup_runs_after_cancel;
pub mod compensations_all_start;
pub mod finishes;
pub mod finishes_after_cancel;
pub mod handlers_finish;
pub mod never_stops;
pub mod no_open_operation;
pub mod no_php_error;
pub mod starts;

use crate::audit::Worlds;
use crate::error::Result;
use crate::rules::Check;
use crate::{ModelOptions, Outcome};
use std::path::Path;

pub struct StandardCheck {
    pub name: &'static str,
    pub assertion: Option<&'static str>,
    pub exists: fn(&Facts) -> bool,
    pub checks: fn(&Facts) -> Vec<Check>,
    pub read: fn(&mut Audited, &mut Outcome) -> Result<()>,
}

#[derive(Default)]
pub struct Facts<'a> {
    pub operations: Vec<&'a str>,
    pub bounded: bool,
    pub cancellable: bool,
    pub awaits: bool,
    pub cleanups: Vec<&'a str>,
    pub compensates: bool,
    pub chooses: bool,
    pub only: Option<&'a [String]>,
}

pub struct Audited<'a, 'b> {
    pub worlds: &'a mut Worlds<'b>,
    pub first: usize,
    pub path: &'a Path,
    pub options: &'a ModelOptions,
    pub is_versioned: bool,
    pub never_finishes: bool,
    pub seconds: u64,
    pub left_out: &'a [String],
    pub uncovered: &'a [String],
}

pub const CHECKS: [StandardCheck; 11] = [
    can_finish::CHECK,
    finishes::CHECK,
    no_open_operation::CHECK,
    no_php_error::CHECK,
    handlers_finish::CHECK,
    finishes_after_cancel::CHECK,
    starts::CHECK,
    awaits_are_yielded::CHECK,
    cleanup_runs_after_cancel::CHECK,
    compensations_all_start::CHECK,
    never_stops::CHECK,
];

impl StandardCheck {
    const PLAIN: Self = Self { name: "", assertion: None, exists: |_| true, checks: |_| vec![], read: |_, _| Ok(()) };
}

pub fn standard(facts: &Facts) -> Vec<Check> {
    let checks = CHECKS.iter().filter(|check| (check.exists)(facts)).flat_map(|check| (check.checks)(facts));

    checks.filter(|check| facts.only.is_none_or(|names| names.contains(&check.name))).collect()
}

pub fn read(audited: &mut Audited, outcome: &mut Outcome) -> Result<()> {
    let named = |check: &&StandardCheck| if check.name == starts::PREFIX { outcome.check.starts_with(check.name) } else { outcome.check == check.name };

    CHECKS.iter().find(named).map_or(Ok(()), |check| (check.read)(audited, outcome))
}

pub fn asserted(method: &str) -> Option<&'static str> {
    match method {
        "assertSound" => Some("Standard"),
        _ => CHECKS.iter().find(|check| check.assertion == Some(method)).map(|check| check.name),
    }
}

pub fn is_reserved(module: &str) -> bool {
    CHECKS.iter().any(|check| check.name == module) || starts::is_definition(module)
}
