use super::call::Call;
use super::inline::{Copied, Inline, is_changed};
use super::names::{self, Variable};
use super::own;
use twa_ir::engine::ContextId;
use twa_ir::graph::{Argument, Creation, FunctionId, Instruction, Line, Name, Nothing, Operand, Parameter, Passing, Place, Routine, Slot, Step};
use twa_ir::values::CallSite;

#[derive(Clone)]
pub(super) struct Given {
    pub slot: Slot,
    pub passing: Passing,
    pub value: Operand,
}

impl<'a> Inline<'a> {
    pub fn given(&mut self, copied: &Copied<'a>, call: &Call<'_>, context: ContextId) -> Result<Vec<Given>, &'static str> {
        let Call { target, arguments, line, .. } = *call;
        let callee = &self.bound.routine(context).routine;
        let mut given = vec![];
        if let Some(slot) = callee.receiver.filter(|slot| callee.captures.iter().all(|capture| capture.slot != *slot)) {
            let value = match method(&copied.own.routine, call.site, target) {
                Some((owner, _)) => self.rename(copied).operand(owner),
                None => self.capture(copied, callee, target, slot, line),
            };
            given.push(Given { slot, passing: Passing::Value, value });
        }
        for capture in &callee.captures {
            let value = self.capture(copied, callee, target, capture.slot, line);
            given.push(Given { slot: capture.slot, passing: capture.passing, value });
        }
        for (position, parameter) in callee.parameters.iter().enumerate() {
            if parameter.is_variadic {
                let rest = self.rest(copied, arguments.get(position..).unwrap_or_default())?;
                let value = self.computed(own::compute(own::LIST, rest), line);
                given.push(Given { slot: parameter.slot, passing: parameter.passing, value });
                continue;
            }
            let value = match argument(callee, position, parameter, arguments)? {
                Some(value) => {
                    let value = self.rename(copied).operand(value);

                    Some(self.kept(value, line))
                }
                None => self.default(copied, call.site, parameter, line),
            };
            given.extend(value.map(|value| Given { slot: parameter.slot, passing: parameter.passing, value }));
        }

        Ok(given)
    }

    fn rest(&self, copied: &Copied<'a>, arguments: &[Argument]) -> Result<Vec<Operand>, &'static str> {
        let value = |argument: &Argument| match argument {
            Argument::Value(value) => Ok(self.rename(copied).operand(value)),
            Argument::Named(..) | Argument::Spread(_) => Err("a call with a list of arguments"),
        };

        arguments.iter().map(value).collect()
    }

    pub fn coroutine(&mut self, context: ContextId, given: &[Given], target: Operand, line: Line) -> Instruction<Nothing> {
        let callee = &self.bound.routine(context).routine;
        if callee.captures.is_empty() {
            let value = |slot| given.iter().find(|given| given.slot == slot).map_or(Operand::NULL, |given| given.value.clone());

            return Instruction::New(Creation::Closure { function: FunctionId(context.0), captures: names::given(callee).into_iter().map(value).collect() });
        }
        let is_parameter = |given: &&Given| callee.parameters.iter().any(|parameter| parameter.slot == given.slot);
        let mut value = target;
        for own in given.iter().filter(is_parameter) {
            let name = Operand::text(names::variable(callee, Variable::Slot(own.slot)));
            value = self.computed(own::compute(own::WITH, vec![value, name, own.value.clone()]), line);
        }

        own::compute(own::COPY, vec![value])
    }

    fn capture(&mut self, copied: &Copied<'a>, callee: &Routine<Nothing>, target: &Operand, slot: Slot, line: Line) -> Operand {
        let target = self.rename(copied).operand(target);
        let name = Operand::text(names::variable(callee, Variable::Slot(slot)));

        self.computed(own::compute(own::CAPTURE, vec![target, name]), line)
    }

    fn kept(&mut self, value: Operand, line: Line) -> Operand {
        match value {
            Operand::Slot(slot) => self.computed(Instruction::Load(Place::slot(slot), own::row(own::COPY)), line),
            _ => value,
        }
    }

    fn default(&mut self, copied: &Copied<'a>, site: CallSite, parameter: &Parameter, line: Line) -> Option<Operand> {
        let is_own = |context: &&ContextId| Some(self.bound.routine(**context).key.function) == parameter.default;
        let context = copied.own.defaults.get(&site)?.iter().find(is_own).copied()?;
        let into = self.register();
        self.enter(context, &[], into, line);

        Some(Operand::Register(into))
    }

    pub fn computed(&mut self, instruction: Instruction<Nothing>, line: Line) -> Operand {
        let into = self.register();
        self.push(Some(into), instruction, line);

        Operand::Register(into)
    }
}

fn argument<'g>(callee: &Routine<Nothing>, position: usize, parameter: &Parameter, arguments: &'g [Argument]) -> Result<Option<&'g Operand>, &'static str> {
    for (index, argument) in arguments.iter().enumerate() {
        match argument {
            Argument::Spread(_) => return Err("a call with a list of arguments"),
            Argument::Named(name, value) if *name == callee.slots[parameter.slot] => return Ok(Some(value)),
            Argument::Value(value) if index == position => return Ok(Some(value)),
            Argument::Named(..) | Argument::Value(_) => {}
        }
    }

    Ok(None)
}

pub(super) fn method<'r>(routine: &'r Routine<Nothing>, site: CallSite, target: &Operand) -> Option<(&'r Operand, &'r [(Name, FunctionId)])> {
    let Operand::Register(target) = target else { return None };
    let makes = |step: &&Step<Nothing>| step.into == Some(*target);
    let mut made = routine.blocks.iter().flat_map(|block| &block.steps).filter(makes);
    let only = made.next().filter(|_| made.next().is_none());
    let step = routine.blocks[site.block].steps[..site.step].iter().rfind(makes).or(only)?;
    match &step.instruction {
        Instruction::New(Creation::Method { owner: Operand::Slot(slot), .. }) if is_changed(routine, *slot) => None,
        Instruction::New(Creation::Method { owner, targets }) => Some((owner, targets)),
        _ => None,
    }
}
