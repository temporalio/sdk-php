use super::super::class::{Class::NotKnown, ENVIRONMENT, INPUT, OUTPUT, PURE, RANDOM, SHARED_STATE};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["mongodb"],
    functions: Rows {
        other: Some(INPUT),
        rows: &[
            (
                PURE,
                &[
                    "mongodb\\bson\\*",
                    "mongodb\\driver\\bulkwrite::*",
                    "mongodb\\driver\\bulkwritecommand::*",
                    "mongodb\\driver\\bulkwritecommandresult::*",
                    "mongodb\\driver\\command::*",
                    "mongodb\\driver\\exception\\*",
                    "mongodb\\driver\\monitoring\\*",
                    "mongodb\\driver\\query::*",
                    "mongodb\\driver\\readconcern::*",
                    "mongodb\\driver\\readpreference::*",
                    "mongodb\\driver\\serverapi::*",
                    "mongodb\\driver\\serverdescription::*",
                    "mongodb\\driver\\topologydescription::*",
                    "mongodb\\driver\\writeconcern::*",
                    "mongodb\\driver\\writeconcernerror::*",
                    "mongodb\\driver\\writeerror::*",
                    "mongodb\\driver\\writeresult::*",
                ],
            ),
            (RANDOM, &["mongodb\\driver\\bulkwrite::insert", "mongodb\\driver\\bulkwritecommand::insertone"]),
            (OUTPUT, &["mongodb\\driver\\monitoring\\mongoc_log"]),
            (SHARED_STATE, &["mongodb\\driver\\monitoring\\addsubscriber", "mongodb\\driver\\monitoring\\removesubscriber"]),
            (
                NotKnown("the class of the object decides"),
                &[
                    "mongodb\\bson\\binaryinterface::*",
                    "mongodb\\bson\\decimal128interface::*",
                    "mongodb\\bson\\javascriptinterface::*",
                    "mongodb\\bson\\objectidinterface::*",
                    "mongodb\\bson\\persistable::*",
                    "mongodb\\bson\\regexinterface::*",
                    "mongodb\\bson\\serializable::*",
                    "mongodb\\bson\\timestampinterface::*",
                    "mongodb\\bson\\unserializable::*",
                    "mongodb\\bson\\utcdatetimeinterface::*",
                    "mongodb\\driver\\monitoring\\commandsubscriber::*",
                    "mongodb\\driver\\monitoring\\logsubscriber::*",
                    "mongodb\\driver\\monitoring\\sdamsubscriber::*",
                ],
            ),
            (NotKnown("the classes in the document decide which code runs"), &["mongodb\\bson\\document::tophp", "mongodb\\bson\\packedarray::tophp"]),
        ],
    },
    constants: Rows { other: Some(PURE), rows: &[(ENVIRONMENT, &["MONGODB_*"])] },
};
