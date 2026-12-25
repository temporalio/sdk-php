use crate::bind::{Bind, Made, Steps};
use crate::declaration::{Shape, Type};
use crate::index::source::Origin;
use crate::late::{Block, Late, Routine, Step};
use twa_ir::graph::{End, FunctionId, Instruction, LIBRARY, Operand, Passing, Reach};

const VALUE: Operand = Operand::Register(0);
const RESULT: Operand = Operand::Register(1);

impl Bind<'_> {
    pub(in crate::bind) fn outside(&self, function: FunctionId) -> Option<String> {
        let (function, class) = match self.made(function) {
            None => (function, None),
            Some(Made::Scoped { function, scope, .. }) => (function, Some(scope.class.clone())),
            Some(_) => return None,
        };
        let unit = self.index.unit_with(function)?;
        let Origin::Package(package) = &unit.origin else { return None };
        let own = self.index.routine(function);
        let is_outside = own.signature.shape != Shape::Value && !self.library.reads(package);

        let class = class.filter(|class| !class.is_empty()).map_or(String::new(), |class| format!("{class}::"));

        is_outside.then(|| format!("the body of {class}{} in the package {}", own.routine.name, package.name))
    }

    pub(in crate::bind) fn left_out(&self, function: FunctionId, steps: &Steps<'_>) -> FunctionId {
        let is_left_out = self.outside(steps.facts.function()).is_some() && self.outside(function).is_some();

        if is_left_out { self.add(Made::Outside(function)) } else { function }
    }

    pub(super) fn without_body(&self, function: FunctionId) -> Routine {
        let routine = self.ready_routine(function);
        let reason = self.outside(function).unwrap_or_default();
        let signature = self.place_of(function);
        let line = signature.signature.as_ref().map_or(0, |signature| signature.line);
        let slots = routine.receiver.into_iter().chain(routine.captures.iter().chain(&routine.parameters).map(|own| own.slot));
        let is_shared = routine.captures.iter().chain(&routine.parameters).any(|own| own.passing != Passing::Value);
        let reach = if is_shared { Reach::Frame } else { Reach::Values(slots.map(Operand::Slot).collect()) };
        let unknown = Step { into: Some(0), instruction: Instruction::Unknown { kind: LIBRARY.into(), reason: reason.into(), reach }, line };
        let result = Step { into: Some(1), instruction: Late::Result(VALUE).into(), line };
        let (steps, value) = match signature.result() {
            Some(Type::Void) => (vec![unknown], Operand::NULL),
            Some(_) => (vec![unknown, result], RESULT),
            None => match self.claim_of_body(function) {
                Some(claimed) => (vec![unknown, Step { into: Some(1), instruction: claimed.instruction(VALUE), line }], RESULT),
                None => (vec![unknown], VALUE),
            },
        };
        let block = Block { steps, end: End::Return(value), line, handler: None, error: None, abandon: None };

        Routine { is_coroutine: false, registers: 2, blocks: vec![block], ..routine }
    }
}
