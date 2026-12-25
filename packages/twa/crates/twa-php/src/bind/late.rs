use super::{Bind, Steps};
use crate::late::{Instruction, Late};
use twa_ir::graph::{Nothing, Operand, Reach, Step};

impl Bind<'_> {
    pub(super) fn late_step(&self, step: &Step<Late>, mut steps: Steps<'_>) -> Vec<Step<Nothing>> {
        let value = match &step.instruction {
            Instruction::Late(late) => self.late(late, &mut steps),
            instruction @ (Instruction::Load(..) | Instruction::Store(..) | Instruction::Refer(_) | Instruction::Bind(..) | Instruction::Unset(_)) => {
                self.access(instruction, false, &mut steps)
            }
            Instruction::Compute(..) | Instruction::New(_) | Instruction::Call(..) | Instruction::Unknown { .. } => {
                steps.unknown("Step", "a step that is not late", Reach::Frame)
            }
        };

        steps.into(step.into, value)
    }

    fn late(&self, late: &Late, steps: &mut Steps<'_>) -> Operand {
        match late {
            Late::Prepare(callee) => self.callee(callee, steps),
            Late::Pass { .. } => steps.unknown("Argument", "an argument without a call", Reach::Frame),
            Late::Give(given) => self.give(given, steps),
            Late::Call(called) => self.call(called, steps),
            Late::Constant(names) => self.constant(names, steps),
            Late::ClassConstant { class, name } => self.class_constant(class, name, steps),
            Late::InstanceOf(value, classes) => self.instance_of(value, classes, steps),
            Late::Clone(object) => self.clone(object, steps),
            Late::Callable(value) => self.new_callable(value, steps),
            Late::Iterate(iteration, passed, position) => self.iterate(*iteration, passed, *position, steps),
            Late::Declare(declaration, value) => self.declare(declaration, value.as_ref(), steps),
            Late::Evaluate(inclusion, path) => self.evaluate(*inclusion, path, steps),
            Late::Result(value) => self.result(value, steps),
            Late::Access { instruction, is_first } => self.access(instruction, *is_first, steps),
        }
    }
}
