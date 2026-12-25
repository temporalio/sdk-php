use crate::facts::{Act, Facts, Zone, construct};
use twa_ir::engine::ContextId;
use twa_ir::graph::{Line, Name};
use twa_ir::questions::{Caller, Reading};

pub const ARGUMENT: &str = "an argument that is not known";

pub trait Rule: Sync {
    fn definition(&self) -> Definition;

    fn check(&self, facts: &Facts<'_>) -> Vec<Found>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Definition {
    pub code: &'static str,
    pub reason: &'static str,
    pub message: &'static str,
    pub covers_packages: bool,
}

pub struct Found {
    pub place: FoundAt,
    pub construct: String,
    pub message: Option<&'static str>,
    pub unknown: Option<Name>,
    pub then: Vec<ContextId>,
}

pub enum FoundAt {
    Code(ContextId, Line),
    Way(Vec<Caller>),
    Declaration { file: Name, line: Line, name: Name },
}

impl Found {
    pub fn new(place: FoundAt, construct: String) -> Self {
        Self { place, construct, message: None, unknown: None, then: vec![] }
    }

    pub fn in_code(context: ContextId, line: Line, construct: String) -> Self {
        Self::new(FoundAt::Code(context, line), construct)
    }

    pub fn by_act(act: Act) -> Self {
        Self { unknown: act.unknown, ..Self::in_code(act.context, act.line, act.construct) }
    }

    pub fn in_zone(facts: &Facts<'_>, zone: &Zone, act: Act) -> Option<Self> {
        let Act { context, line, construct, unknown } = act;
        let mut way = facts.way_in(zone, context)?;
        way.push(Caller { context, line, unknown: None });
        let construct = facts.leave_the_sdk(&mut way).map_or(construct, |method| crate::facts::construct(&method));

        Some(Self { unknown, ..Self::new(FoundAt::Way(way), construct) })
    }

    pub fn of(reading: &Reading) -> Self {
        let unknown = (!reading.is_certain).then(|| ARGUMENT.into());

        Self { unknown, ..Self::in_code(reading.context, reading.line, construct(&reading.row)) }
    }
}
