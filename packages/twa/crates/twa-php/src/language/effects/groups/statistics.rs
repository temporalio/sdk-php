use super::super::class::{Class::NotKnown, INPUT, OUTPUT, PURE, RANDOM, SHARED_STATE};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["stats", "svm"],
    functions: Rows {
        other: Some(PURE),
        rows: &[
            (RANDOM, &["stats_rand_*", "svm::crossvalidate"]),
            (INPUT, &["svmmodel::__construct", "svmmodel::load"]),
            (OUTPUT, &["svmmodel::save"]),
            (SHARED_STATE, &["stats_rand_get_seeds", "stats_rand_setall"]),
            (PURE, &["stats_rand_phrase_to_seeds"]),
            (NotKnown("the training can read a file or take random data"), &["svm::train"]),
        ],
    },
    constants: Rows { other: Some(PURE), rows: &[] },
};
