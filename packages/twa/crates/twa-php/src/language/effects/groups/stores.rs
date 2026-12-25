use super::super::class::{INPUT, PURE, SHARED_STATE};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["aerospike", "leveldb"],
    functions: Rows {
        other: Some(INPUT),
        rows: &[
            (
                PURE,
                &[
                    "aerospike::getkeydigest",
                    "aerospike::initkey",
                    "aerospike::predicatebetween",
                    "aerospike::predicatecontains",
                    "aerospike::predicateequals",
                    "aerospike::predicategeocontainsgeojsonpoint",
                    "aerospike::predicategeocontainspoint",
                    "aerospike::predicategeowithingeojsonregion",
                    "aerospike::predicategeowithinradius",
                    "aerospike::predicaterange",
                    "aerospike\\bytes::*",
                    "leveldbwritebatch::*",
                ],
            ),
            (SHARED_STATE, &["aerospike::setdeserializer", "aerospike::setloghandler", "aerospike::setloglevel", "aerospike::setserializer"]),
        ],
    },
    constants: Rows { other: Some(PURE), rows: &[] },
};
