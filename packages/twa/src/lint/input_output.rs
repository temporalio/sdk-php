use super::rule::Rule;
use crate::php::INPUT_OUTPUT;

pub(super) const RULE: Rule = Rule {
    reason: INPUT_OUTPUT,
    instances: &[
        "directoryiterator",
        "filesystemiterator",
        "recursivedirectoryiterator",
        "globiterator",
        "splfileobject",
        "spltempfileobject",
        "pdo",
        "mysqli",
        "sqlite3",
        "phar",
        "phardata",
        "soapclient",
    ],
    ..Rule::NONE
};
