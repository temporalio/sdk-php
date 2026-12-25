use crate::declared::short_name;
use std::collections::{BTreeMap, BTreeSet};
use twa_ir::graph::{Constant, Creation, Instruction, Operand};
use twa_ir::value::Classes;
use twa_ir::values::Bound;
use twa_php::language::{self, Operator};

pub const PHP_ERROR: &str = "Error";
const RUNTIME: [&str; 16] = [
    "BadMethodCallException",
    "InvalidArgumentException",
    "LengthException",
    "LogicException",
    "Temporal\\Exception\\Failure\\ActivityFailure",
    "Temporal\\Exception\\Failure\\ApplicationFailure",
    "Temporal\\Exception\\Failure\\CanceledFailure",
    "Temporal\\Exception\\Failure\\ChildWorkflowFailure",
    "Temporal\\Exception\\Failure\\NexusOperationFailure",
    "Temporal\\Exception\\Failure\\ServerFailure",
    "Temporal\\Exception\\Failure\\TerminatedFailure",
    "Temporal\\Exception\\Failure\\TimeoutFailure",
    "Temporal\\Exception\\MarshallerException",
    "Temporal\\Internal\\Promise\\Reasons",
    "Temporal\\Nexus\\Exception\\HandlerException",
    "TypeError",
];

pub fn subclasses(bound: &Bound, classes: &dyn Classes) -> BTreeMap<String, BTreeSet<String>> {
    let mut asked = BTreeSet::from([PHP_ERROR.to_string()]);
    let mut made: BTreeSet<String> = language::subclasses(PHP_ERROR).iter().map(ToString::to_string).collect();
    for step in bound.routines().flat_map(|own| &own.routine.blocks).flat_map(|block| &block.steps) {
        match &step.instruction {
            Instruction::Compute(row, operands) if Operator::of(row) == Some(Operator::InstanceOf) => asked.extend(operands[1..].iter().filter_map(known)),
            Instruction::Compute(row, operands) if Operator::of(row) == Some(Operator::Throwable) => made.extend(known(&operands[0])),
            Instruction::New(Creation::Object { class, .. }) => {
                made.insert(class.to_string());
            }
            _ => {}
        }
    }
    made.extend(asked.iter().cloned());
    let runtime = RUNTIME.map(|class| (short_name(class).to_string(), class.to_string()));
    let tags: Vec<_> = runtime.into_iter().chain(made.into_iter().map(|class| (class.clone(), class))).collect();
    let below = |parent: &String| tags.iter().filter(|(_, class)| classes.is_a(class, parent)).map(|(tag, _)| tag.clone()).collect();

    asked.into_iter().map(|parent| (parent.clone(), below(&parent))).collect()
}

fn known(operand: &Operand) -> Option<String> {
    match operand {
        Operand::Constant(Constant::Text(text)) => std::str::from_utf8(text).ok().map(Into::into),
        _ => None,
    }
}
