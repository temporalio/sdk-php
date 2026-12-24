use super::rule::Rule;

pub(super) const IDENTITY: &str = "object identity";

pub(super) const RULE: Rule = Rule { reason: IDENTITY, functions: &["spl_object_id", "spl_object_hash"], ..Rule::NONE };
