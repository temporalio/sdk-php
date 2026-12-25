use super::Function;
use crate::types::Kind;

pub const USLEEP: Function = Function { name: "usleep", result: Some(|_| Kind::Null.into()), ..Function::PLAIN };
pub const ERROR_LOG: Function = Function { name: "error_log", result: Some(|_| Kind::Null.into()), ..Function::PLAIN };
