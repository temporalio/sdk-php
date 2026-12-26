use super::value::NO_TYPE;
use crate::graph::{Reason, Target};
use crate::ir::{Ir, Origin};
use crate::kind::Kind;
use crate::temporal::go::infection;

const GOES_OVER_A_MAP: Reason = "a library goes over a map in random order here";
const STARTS_A_GOROUTINE: Reason = "a library starts a goroutine here";
const USES_A_CHANNEL: Reason = "a library uses a channel here";

pub struct Library(Vec<Option<Reason>>);

impl Library {
    pub fn new(ir: &Ir) -> Self {
        let functions = ir.functions.iter();
        Self(functions.map(|it| reason(&it.name)).collect())
    }

    pub fn target_in(&self, origin: Origin, target: Target) -> Target {
        if origin == Origin::Own {
            return target;
        }
        let reasons = target.functions.iter().map(|it| self.0[it.row()]);
        let reason = reasons.flatten().next();
        let reason = reason.filter(|_| origin == Origin::Module);
        let unknown = target.unknown.filter(|it| *it != NO_TYPE);
        let mut functions = target.functions;
        functions.retain(|it| self.0[it.row()].is_none());
        Target {
            functions,
            unknown: unknown.or(reason),
            ..target
        }
    }
}

fn reason(function: &str) -> Option<Reason> {
    match infection(function)?.kind {
        Kind::Order => Some(GOES_OVER_A_MAP),
        Kind::Scheduler if function.starts_with("channel ") => Some(USES_A_CHANNEL),
        Kind::Scheduler => Some(STARTS_A_GOROUTINE),
        _ => None,
    }
}
