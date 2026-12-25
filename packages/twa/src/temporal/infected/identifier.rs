use super::row::{Row, row};
use crate::php::CleanWith::Argument;

pub const ROWS: &[Row] = &[
    row("uniqid uuid_create com_create_guid get_resource_id"),
    row("MongoDB\\BSON\\ObjectId::__construct").clean_with(Argument(0)),
    row("MongoDB\\Driver\\BulkWrite::insert MongoDB\\Driver\\BulkWriteCommand::insertOne"),
];
