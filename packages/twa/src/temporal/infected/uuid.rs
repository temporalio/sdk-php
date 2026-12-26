use super::Kind::{self, Host, Identifier, Random, Time};
use super::row::{Row, row};
use crate::php::CleanWith::Argument;

const ROWS: &[(Kind, Row)] = &[
    (Identifier, row("Temporal\\Common\\Uuid::v4")),
    (
        Identifier,
        row("Ramsey\\Uuid\\v1 Ramsey\\Uuid\\v2 Ramsey\\Uuid\\v4 \
             Ramsey\\Uuid\\v6 Ramsey\\Uuid\\v7"),
    ),
    (
        Identifier,
        row("Ramsey\\Uuid\\Uuid*::uuid1 Ramsey\\Uuid\\Uuid*::uuid2 \
             Ramsey\\Uuid\\Uuid*::uuid4 Ramsey\\Uuid\\Uuid*::uuid6 \
             Ramsey\\Uuid\\Uuid*::uuid7"),
    ),
    (
        Identifier,
        row("Ramsey\\Uuid\\Uuid*::fromDateTime").clean_with(Argument(2)),
    ),
    (
        Identifier,
        row("Ramsey\\Uuid\\Generator\\*::generate").except(
            "Ramsey\\Uuid\\Generator\\DefaultNameGenerator::generate \
             Ramsey\\Uuid\\Generator\\PeclUuidNameGenerator::generate",
        ),
    ),
    (
        Random,
        row("Ramsey\\Uuid\\Provider\\Node\\RandomNodeProvider::getNode"),
    ),
    (
        Host,
        row(
            "Ramsey\\Uuid\\Provider\\Node\\FallbackNodeProvider::getNode \
             Ramsey\\Uuid\\Provider\\Node\\SystemNodeProvider::getNode \
             Ramsey\\Uuid\\Provider\\Dce\\SystemDceSecurityProvider::get*",
        ),
    ),
    (
        Time,
        row("Ramsey\\Uuid\\Provider\\Time\\SystemTimeProvider::getTime"),
    ),
];

pub fn infection_of_an_uuid(function: &str) -> Option<(Kind, &'static Row)> {
    let (kind, row) = ROWS.iter().find(|(_, row)| row.has(function))?;
    Some((*kind, row))
}
