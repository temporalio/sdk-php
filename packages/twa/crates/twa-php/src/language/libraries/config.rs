use super::super::functions::When::Always;
use super::super::functions::{When, row};
use super::super::types::Types;
use super::Library;
use twa_ir::effect::Read::{self, Environment, SharedState};

const READS: &[(When, Read)] = &[(Always, Environment), (When::CanBe(0, Types::ARRAY), SharedState)];

pub const LIBRARY: Library =
    Library { classes: &[], signatures: &["config	-	mixed	key:array,null,string:?	default:mixed:?"], facts: &[row("config").holds_objects().reads(READS)] };
