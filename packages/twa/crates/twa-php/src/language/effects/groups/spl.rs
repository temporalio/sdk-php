use super::super::class::{Class::NotKnown, ENVIRONMENT, PURE, SHARED_STATE};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["spl"],
    functions: Rows {
        other: Some(PURE),
        rows: &[
            (ENVIRONMENT, &["spl_autoload_functions", "spl_classes", "splobjectstorage::gethash"]),
            (SHARED_STATE, &["spl_autoload", "spl_autoload_call", "spl_autoload_extensions", "spl_autoload_register", "spl_autoload_unregister"]),
            (
                NotKnown("the class of the object decides"),
                &[
                    "filteriterator::accept",
                    "outeriterator::getinneriterator",
                    "recursiveiterator::*",
                    "seekableiterator::seek",
                    "splheap::compare",
                    "splobserver::update",
                    "splsubject::*",
                ],
            ),
        ],
    },
    constants: Rows { other: Some(PURE), rows: &[] },
};
