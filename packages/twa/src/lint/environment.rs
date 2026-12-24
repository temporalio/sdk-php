use super::rule::Rule;
use crate::php::ENVIRONMENT;

pub(super) const RULE: Rule =
    Rule { reason: ENVIRONMENT, variables: &["$_ENV", "$_SERVER", "$_GET", "$_POST", "$_COOKIE", "$_FILES", "$_SESSION", "$_REQUEST"], ..Rule::NONE };
