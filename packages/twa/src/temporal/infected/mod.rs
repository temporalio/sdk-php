mod carbon;
mod client;
mod database;
mod file;
mod host;
mod identifier;
mod network;
mod output;
mod process;
mod random;
mod replay;
mod row;
mod search;
mod shared_state;
mod time;
mod uuid;
mod wait;

pub use crate::kind::Kind;
pub use replay::DIFFERENT_IN_A_REPLAY;
pub use row::{Row, covers, is_a_group, row};
pub use search::{clean_with, infected, infection};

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
