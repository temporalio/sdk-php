use super::joins::{Join, join_after};
use super::touches::Touch;
use super::walk::At;
use crate::context::ContextId;
use crate::effect::Writes;
use crate::graph::{Argument, Base, BlockId, Creation, End, Instruction, Key, Link, Meaning, Nothing, Operand, Place, Register, Slot, Step};
use crate::value::Source;
use crate::values::{Bound, Cell, Owner};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Node {
    Register(ContextId, Register),
    Slot(ContextId, Slot),
    Cell(Cell),
    Result(ContextId),
    Suspended(ContextId),
    Test(ContextId, Join),
}

impl Node {
    pub fn is_test(&self) -> bool {
        matches!(self, Self::Test(..))
    }

    fn of(context: ContextId, operand: &Operand) -> Option<Self> {
        match operand {
            Operand::Register(register) => Some(Self::Register(context, *register)),
            Operand::Slot(slot) => Some(Self::Slot(context, *slot)),
            Operand::Constant(_) | Operand::Function(_) => None,
        }
    }

    pub fn is_in(&self, context: ContextId, operand: &Operand) -> bool {
        Self::of(context, operand).as_ref() == Some(self)
    }

    fn is_base(&self, context: ContextId, base: &Base<Nothing>) -> bool {
        matches!(base, Base::Slot(slot) if *self == Self::Slot(context, *slot))
    }

    fn is_local(&self, context: ContextId) -> bool {
        match self {
            Self::Register(own, _) | Self::Slot(own, _) | Self::Result(own) | Self::Suspended(own) | Self::Test(own, Join::Block(_) | Join::Return) => {
                *own == context
            }
            Self::Cell(_) | Self::Test(_, Join::Never) => false,
        }
    }

    pub fn is_used(&self, context: ContextId, step: &Step<Nothing>) -> bool {
        let is_read = !matches!(step.instruction, Instruction::Store(..) | Instruction::Bind(..) | Instruction::Unset(_));

        step.instruction.operands().into_iter().any(|operand| self.is_in(context, operand))
            || is_read && step.instruction.places().into_iter().any(|place| self.is_base(context, &place.base))
    }

    pub fn is_at_end(&self, context: ContextId, end: &End) -> bool {
        end.operands().into_iter().any(|operand| self.is_in(context, operand))
    }

    pub fn after_step(&self, bound: &Bound, at: At<'_>, step: &Step<Nothing>, touch: Option<&Touch>) -> Vec<Self> {
        let context = at.context;
        let into = step.into.map(|into| Self::Register(context, into));
        let mut nodes = vec![];
        if !self.is_replaced(context, step, touch) {
            nodes.push(self.clone());
        }
        let is_read = matches!((self, touch), (Self::Cell(cell), Some(touch)) if touch.reads(cell, step));
        if !(self.is_used(context, step) || is_read || self.chooses(context, step)) {
            return nodes;
        }
        match &step.instruction {
            Instruction::Store(place, value) | Instruction::Bind(place, value) => {
                if !(self.is_in(context, value) || self.is_test()) {
                    return nodes;
                }
                nodes.extend(Self::written(context, place, touch));
                nodes.extend(into);
            }
            Instruction::Unset(place) if self.is_test() => nodes.extend(Self::written(context, place, touch)),
            Instruction::New(Creation::Closure { function, captures }) => {
                for (context_of, own) in (0..).map(ContextId).zip(bound.routines()).filter(|(_, own)| own.key.function == *function) {
                    let held = own.routine.captures.iter().zip(captures).filter(|(_, value)| self.is_in(context, value));
                    nodes.extend(held.map(|(parameter, _)| Self::Slot(context_of, parameter.slot)));
                }
            }
            Instruction::New(Creation::Method { .. }) => {}
            Instruction::New(Creation::Object { fields, .. }) => {
                let names = fields.iter().filter(|(_, value)| self.is_in(context, value)).map(|(name, _)| Some(Key::text(name)));
                nodes.extend(at.site().into_iter().flat_map(|site| names.clone().map(move |key| Self::Cell(Cell { owner: Owner::Object(site), key }))));
            }
            Instruction::Compute(row, _) if row.meaning == Meaning::Claim => {
                let given = at.site().map(|site| Self::Cell(Cell { owner: Owner::Given(Source::Step(site).into()), key: None }));
                nodes.extend(into.into_iter().chain(given));
            }
            Instruction::Unknown { .. } => {
                let given = touch.into_iter().flat_map(|touch| &touch.given);
                nodes.extend(given.map(|site| Self::Cell(Cell { owner: Owner::Object(*site), key: None })));
                nodes.extend(into);
            }
            _ => nodes.extend(Self::results(context, step, touch)),
        }

        nodes
    }

    fn written(context: ContextId, place: &Place<Nothing>, touch: Option<&Touch>) -> impl Iterator<Item = Self> {
        let slot = match place.base {
            Base::Slot(slot) if !place.links.iter().any(|link| matches!(link, Link::Field(_))) => Some(Self::Slot(context, slot)),
            _ => None,
        };
        let cells = touch.and_then(|touch| touch.written.as_ref()).into_iter().flat_map(|reached| &reached.cells);

        slot.into_iter().chain(cells.cloned().map(Self::Cell))
    }

    pub fn results(context: ContextId, step: &Step<Nothing>, touch: Option<&Touch>) -> Vec<Self> {
        let changes_first = touch.and_then(|touch| touch.effect.as_ref()).is_some_and(|effect| effect.writes == Writes::First);
        let changed = match &step.instruction {
            Instruction::Compute(_, operands) if changes_first => operands.first().and_then(|first| Self::of(context, first)),
            _ => None,
        };

        step.into.map(|into| Self::Register(context, into)).into_iter().chain(changed).collect()
    }

    pub fn inside(&self, bound: &Bound, at: At<'_>, step: &Step<Nothing>, callee: ContextId) -> Vec<Self> {
        let mut nodes = vec![self.clone()];
        let routine = &bound.routine(callee).routine;
        let slot = |slot| Self::Slot(callee, slot);
        match &step.instruction {
            Instruction::Call(_, arguments) => {
                for (position, argument) in arguments.iter().enumerate().filter(|(_, argument)| self.is_in(at.context, argument.operand())) {
                    let is_given = |(index, parameter): &(usize, &crate::graph::Parameter)| match argument {
                        Argument::Value(_) => *index == position || parameter.is_variadic && *index < position,
                        Argument::Named(name, _) => *name == routine.slots[parameter.slot],
                        Argument::Spread(_) => *index >= position,
                    };
                    nodes.extend(routine.parameters.iter().enumerate().filter(is_given).map(|(_, parameter)| slot(parameter.slot)));
                }
            }
            _ if self.is_used(at.context, step) => nodes.extend(routine.parameters.iter().map(|parameter| slot(parameter.slot))),
            _ => {}
        }

        nodes
    }

    pub fn outside(&self, at: At<'_>, step: &Step<Nothing>, callee: ContextId) -> Option<Self> {
        let into = step.into.map(|into| Self::Register(at.context, into));
        let is_suspended = at.own.suspended.get(&at.place).is_some_and(|given| given.contains(&callee));
        if *self == if is_suspended { Self::Suspended(callee) } else { Self::Result(callee) } {
            return into;
        }

        (!self.is_local(callee) && Some(self) != into.as_ref()).then(|| self.clone())
    }

    pub fn after_end(&self, at: At<'_>, end: &End, next: Option<BlockId>) -> Vec<Self> {
        let is_over = |join| next.is_some_and(|next| join == Join::Block(next));
        let mut nodes = vec![];
        if !matches!(self, Self::Test(own, join) if *own == at.context && is_over(*join)) {
            nodes.push(self.clone());
        }
        let is_used = self.is_at_end(at.context, end);
        match end {
            End::Branch { .. } if is_used => {
                let join = join_after(at.own, at.place.block);
                nodes.extend((!is_over(join)).then_some(Self::Test(at.context, join)));
            }
            End::Suspend { value, into, .. } if is_used => {
                nodes.push(Self::Register(at.context, *into));
                nodes.extend(self.is_in(at.context, value).then_some(Self::Suspended(at.context)));
            }
            End::Return(_) if is_used || *self == Self::Test(at.context, Join::Return) => nodes.push(Self::Result(at.context)),
            _ => {}
        }

        nodes
    }

    fn chooses(&self, context: ContextId, step: &Step<Nothing>) -> bool {
        let is_fixed = |operand: &Operand| matches!(operand, Operand::Constant(_));
        let is_choice = match &step.instruction {
            Instruction::Compute(row, _) => row.meaning == Meaning::Copy,
            Instruction::Store(place, value) => is_fixed(value) || changes_length(place),
            Instruction::Unset(place) => changes_length(place),
            _ => false,
        };

        is_choice && matches!(self, Self::Test(own, Join::Block(_)) if *own == context)
    }

    fn is_replaced(&self, context: ContextId, step: &Step<Nothing>, touch: Option<&Touch>) -> bool {
        match self {
            Self::Register(own, register) => *own == context && step.into == Some(*register),
            Self::Slot(own, slot) => {
                let (Instruction::Store(place, _) | Instruction::Bind(place, _) | Instruction::Unset(place)) = &step.instruction else { return false };

                *own == context && place.links.is_empty() && matches!(place.base, Base::Slot(base) if base == *slot)
            }
            Self::Cell(cell) => {
                touch.and_then(|touch| touch.written.as_ref()).is_some_and(|reached| reached.is_certain && reached.is_whole && reached.cells.contains(cell))
            }
            Self::Result(_) | Self::Suspended(_) | Self::Test(..) => false,
        }
    }
}

fn changes_length(place: &Place<Nothing>) -> bool {
    let mut items = place.links.iter().filter(|link| !matches!(link, Link::Field(_)));

    matches!((items.next(), items.next()), (Some(Link::Append | Link::Index(Operand::Register(_) | Operand::Slot(_))), None))
}
