use super::super::functions::When::Always;
use super::super::functions::row;
use super::Library;
use twa_ir::effect::Read::Output;

pub const LIBRARY: Library = Library {
    classes: &["Buggregator\\Trap\\Client\\TrapHandle"],
    signatures: &["trap	-	buggregator\\trap\\client\\traphandle	values:mixed:+"],
    facts: &[row("trap").holds_objects().reads(&[(Always, Output)])],
};
