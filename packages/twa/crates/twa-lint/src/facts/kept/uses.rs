use super::super::Facts;
use super::constant::{Routine, Tree};
use super::filled::before_each_block;
use super::owner::{Owner, Use};
use std::collections::BTreeSet;
use twa_ir::context::ContextId;
use twa_ir::graph::{BlockId, Constant, End, Instruction, Meaning, Name, Nothing, Site, Slot, Step};
use twa_ir::questions::Touch;
use twa_ir::values::Cell;

pub type Spot = (ContextId, Site);

#[derive(Default)]
pub struct Uses {
    pub cells: BTreeSet<Cell>,
    pub slots: BTreeSet<(ContextId, Slot)>,
    pub asked: BTreeSet<Spot>,
    pub neutral: BTreeSet<Spot>,
    pub neutral_ends: BTreeSet<(ContextId, BlockId)>,
    pub is_asked_at_an_end: bool,
}

#[derive(Default)]
struct Values {
    starts: Vec<Tree>,
    writes: Vec<Tree>,
}

impl Uses {
    pub fn of(facts: &Facts<'_>, name: &Name, start: Option<Constant>) -> Option<Self> {
        let is_variable = start.is_none();
        let mut values = Values { starts: start.into_iter().map(Tree::Constant).collect(), writes: vec![] };
        let mut owners = vec![];
        for (context, own) in (0..).map(ContextId).zip(facts.bound.routines()) {
            let mut owner = Owner { name, slot: None, routine: Routine { context, own, touches: &facts.touches } };
            if owner.routine.steps().any(|(_, step)| owner.is_named(step)) {
                owner.slot = if is_variable { Some(owner.variable()?) } else { None };
                owners.push(owner);
            }
        }
        for owner in &owners {
            for (place, step) in owner.routine.steps() {
                match owner.used(step, touch(facts, owner, place))? {
                    Use::Start(value) => add(&mut values.starts, value),
                    Use::Write(value) => add(&mut values.writes, value),
                    Use::Read | Use::Nothing => {}
                }
            }
        }
        let (start, value) = values.only()?;
        let mut uses = Self::default();
        if let Some(value) = value {
            let Tree::Constant(start) = start else { return None };
            owners.iter().for_each(|owner| uses.add(facts, owner, &start, &value));
        }

        Some(uses)
    }

    fn add(&mut self, facts: &Facts<'_>, owner: &Owner<'_>, start: &Constant, value: &Tree) {
        let context = owner.routine.context;
        self.slots.extend(owner.slot.map(|slot| (context, slot)));
        for (block, mut filled) in before_each_block(owner, start) {
            let own = &owner.routine.own.routine.blocks[block];
            for (position, step) in own.steps.iter().enumerate() {
                let site = owner.routine.own.sites[block].get(position).map(|site| (context, *site));
                if owner.reads(step) && !filled.is_sure {
                    self.asked.extend(site);
                }
                if owner.is_whole_write(step) || is_copy_of(owner, step, value) || is_copy(step) && filled.has(step.instruction.operands()[0]) {
                    self.neutral.extend(site);
                }
                if owner.reads(step) || owner.is_whole_write(step) {
                    self.cells.extend(touch(facts, owner, (block, position)).into_iter().flat_map(cells));
                }
                filled = filled.after(owner, step);
            }
            if let End::Return(result) = &own.end
                && (filled.has(result) || owner.is_given(vec![result]) && filled.is_sure || owner.routine.tree(result).as_ref() == Some(value))
            {
                self.neutral_ends.insert((context, block));
            }
            self.is_asked_at_an_end |= owner.is_given(own.end.operands()) && !filled.is_sure;
        }
    }
}

impl Values {
    fn only(self) -> Option<(Tree, Option<Tree>)> {
        let [start] = <[Tree; 1]>::try_from(self.starts).ok()?;
        let mut writes = self.writes.into_iter();
        let value = writes.next();

        writes.next().is_none().then(|| (start.clone(), value.filter(|value| *value != start)))
    }
}

fn touch<'f>(facts: &'f Facts<'_>, owner: &Owner<'_>, (block, position): (BlockId, usize)) -> Option<&'f Touch> {
    facts.touches.at(owner.routine.context, *owner.routine.own.sites[block].get(position)?)
}

fn cells(touch: &Touch) -> impl Iterator<Item = Cell> {
    touch.read.iter().chain(touch.written.iter().flat_map(|reached| &reached.cells)).cloned()
}

fn is_copy(step: &Step<Nothing>) -> bool {
    matches!(&step.instruction, Instruction::Compute(row, _) if row.meaning == Meaning::Copy)
}

fn is_copy_of(owner: &Owner<'_>, step: &Step<Nothing>, value: &Tree) -> bool {
    is_copy(step) && owner.routine.tree(step.instruction.operands()[0]).as_ref() == Some(value)
}

fn add(all: &mut Vec<Tree>, value: Tree) {
    if !all.contains(&value) {
        all.push(value);
    }
}
