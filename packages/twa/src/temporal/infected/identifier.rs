use super::row::{Row, row};

pub const ROWS: &[Row] = &[
    row("uniqid uuid_create com_create_guid"),
    row("spl_object_id spl_object_hash SplObjectStorage::getHash get_resource_id"),
    row("MongoDB\\BSON\\ObjectId::__construct").clean_with(0),
    row("MongoDB\\Driver\\BulkWrite::insert MongoDB\\Driver\\BulkWriteCommand::insertOne"),
];
