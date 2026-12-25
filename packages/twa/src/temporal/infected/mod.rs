mod database;
mod file;
mod host;
mod identifier;
mod kind;
mod network;
mod output;
mod process;
mod random;
mod row;
mod shared_state;
mod time;
mod wait;

pub use kind::Kind;
pub use row::{Row, covers};

pub const INFECTED: &[(Kind, &[Row])] = &[
    (Kind::Time, time::ROWS),
    (Kind::Random, random::ROWS),
    (Kind::Identifier, identifier::ROWS),
    (Kind::Host, host::ROWS),
    (Kind::File, file::ROWS),
    (Kind::Network, network::ROWS),
    (Kind::Database, database::ROWS),
    (Kind::Process, process::ROWS),
    (Kind::Wait, wait::ROWS),
    (Kind::SharedState, shared_state::ROWS),
    (Kind::Output, output::ROWS),
];

pub fn rows() -> impl Iterator<Item = (Kind, &'static Row)> {
    let kinds = INFECTED.iter();
    kinds.flat_map(|(kind, rows)| rows.iter().map(|row| (*kind, row)))
}

pub fn infection(function: &str) -> Option<(Kind, &'static Row)> {
    rows().find(|(_, row)| row.has(function))
}
