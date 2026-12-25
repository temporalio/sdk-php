use super::{Bind, Steps};
use crate::language::{Function, Types};
use twa_ir::graph::{Constant, Instruction, Link, Operand, Place};
use twa_ir::value::{Atom, Content};

const FIELDS: [&str; 3] = ["message", "code", "previous"];

enum Change {
    Nothing,
    Value,
    Unknown,
}

impl Bind<'_> {
    pub(super) fn fill_error(&self, function: Function, receiver: &Operand, arguments: &[Operand], steps: &mut Steps<'_>) -> bool {
        let is_filled = matches!(function.name(), "exception::__construct" | "error::__construct") && arguments.len() <= FIELDS.len()
            || function.name() == "errorexception::__construct" && arguments.len() < FIELDS.len();
        if !is_filled {
            return false;
        }
        let mut stores = vec![];
        for ((name, parameter), argument) in FIELDS.into_iter().zip(function.parameters()).zip(arguments) {
            let content = steps.content(argument);
            let is_accepted = parameter.declared.accepts(&content);
            match change(&content, steps.field(receiver, name).as_ref(), name) {
                Change::Nothing => {}
                Change::Value if is_accepted => stores.push((name, argument.clone())),
                Change::Value | Change::Unknown => return false,
            }
        }
        for (name, value) in stores {
            steps.run(Instruction::Store(Place::value(receiver.clone()).with(Link::Field(Operand::text(name))), value));
        }

        true
    }
}

fn change(value: &Content, old: Option<&Constant>, name: &str) -> Change {
    let nothing = match name {
        "message" => Constant::Absent,
        "code" => Constant::Int(0),
        _ => Constant::Null,
    };
    let is_nothing = |constant: &Constant| *constant == Constant::Absent || *constant == nothing;
    if let Some(Atom::Constant(constant)) = value.single() {
        return if is_nothing(constant) { Change::Nothing } else { Change::Value };
    }
    let can_be_nothing = Types::of(value).has(Types::of_constant(&nothing));

    if can_be_nothing && old != Some(&nothing) { Change::Unknown } else { Change::Value }
}
