use super::side_effect::{evaluate_options, record};
use super::{Method, Unit};
use crate::compiler::OPAQUE;
use crate::types::Type;

pub const UUID: Unit = Unit {
    method: Method {
        name: "uuid",
        model: "A side effect. The model does not know the value.",
        sends: true,
        needs_yield: false,
        result: |_, _, _| Ok(Type::promise(Type::opaque("Ramsey\\Uuid\\UuidInterface"))),
    },
    translate: |compiler, call, _, frame| {
        evaluate_options(compiler, call, 0, frame)?;

        record(compiler, OPAQUE, frame, call)
    },
};
pub const UUID4: Unit = Unit { method: Method { name: "uuid4", ..UUID.method }, ..UUID };
pub const UUID7: Unit = Unit { method: Method { name: "uuid7", ..UUID.method }, ..UUID };
