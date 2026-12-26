mod client;
mod constructs;
mod database;
mod file;
mod host;
mod identifier;
mod network;
mod not_for_workflows;
mod order;
mod output;
mod process;
mod random;
mod scheduler;
mod shared_state;
mod time;
mod wait;

use super::borders::VARIABLES;
use super::name::owner_and_name;
use crate::kind::{Infection, Kind};
use crate::temporal::infected::Row;
use constructs::kind_of_a_construct;

type Rows = &'static [(&'static str, Row)];

const INFECTED: &[(Kind, Rows)] = &[
    (Kind::Time, time::ROWS),
    (Kind::Random, random::ROWS),
    (Kind::Identifier, identifier::ROWS),
    (Kind::Host, host::ROWS),
    (Kind::File, file::ROWS),
    (Kind::Network, network::ROWS),
    (Kind::Network, client::ROWS),
    (Kind::Database, database::ROWS),
    (Kind::Process, process::ROWS),
    (Kind::Wait, wait::ROWS),
    (Kind::SharedState, shared_state::ROWS),
    (Kind::Output, output::ROWS),
    (Kind::Scheduler, scheduler::ROWS),
    (Kind::Order, order::ROWS),
    (Kind::NotForWorkflows, not_for_workflows::ROWS),
];

pub fn rows() -> impl Iterator<Item = (Kind, &'static str, &'static Row)> {
    let kinds = INFECTED.iter();
    kinds.flat_map(|(kind, rows)| rows.iter().map(|(owner, row)| (*kind, *owner, row)))
}

pub fn infection(function: &str) -> Option<Infection> {
    if let Some(kind) = kind_of_a_construct(function) {
        return Some(Infection::of_a_construct(kind));
    }
    let (owner, name) = owner_and_name(function)?;
    let mut rows = rows();
    let (kind, ..) = rows.find(|(_, of, row)| *of == owner && row.has(name))?;
    Some(if VARIABLES.contains(&function) {
        Infection::of_a_variable(kind)
    } else {
        Infection::of_a_call(kind)
    })
}
