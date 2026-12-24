use super::Function;
use crate::types::Kind;

pub const USLEEP: Function = Function { name: "usleep", has_effect: true, result: |_| Kind::Null.into(), ..Function::PLAIN };
pub const ERROR_LOG: Function = Function { name: "error_log", has_effect: true, result: |_| Kind::Null.into(), ..Function::PLAIN };
