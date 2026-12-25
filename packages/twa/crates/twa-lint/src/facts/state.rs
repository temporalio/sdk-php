use super::globals::construct as global;
use super::held::{Held, is_content_of_a_reference};
use super::zone::{Act, Zone, row, steps};
use super::{Facts, Owner as Code, construct};
use std::collections::BTreeSet;
use twa_ir::effect::Writes;
use twa_ir::engine::ContextId;
use twa_ir::graph::{Base, Constant, Instruction, Link, Nothing, Operand, Place, Routine, Step};
use twa_ir::questions::Touch;
use twa_ir::value::Source;
use twa_ir::values::{Cell, OUTSIDE, Owner};
use twa_php::language::{changes_object, function_of};

const NOT_KNOWN: &str = "an object that is not known";
const OWN_DATA: &str = "data that only this code reads";
const THE_DATA: &str = "the data";
const CLONE: &str = "__clone";
const DETAILS: &str = "Temporal\\Workflow::setCurrentDetails";
const DATA_OF_THE_SDK: &str = "Temporal\\Workflow\\";
const MOVES: [&str; 4] = ["end", "next", "prev", "reset"];
const POSITIONS: [&str; 4] = ["current", "key", "next", "prev"];

impl Facts<'_> {
    pub fn writes_outside(&self, zone: &Zone) -> Vec<Act> {
        let held = Held::new(self, zone);
        let own_parts = self.parts_of_clones(zone);
        let reads_positions =
            zone.readers.iter().any(|context| steps(self.bound.routine(*context)).filter_map(|(step, _)| row(step)).any(|name| POSITIONS.contains(&name)));
        let mut acts = vec![];
        for context in zone.contexts().filter(|context| self.holds_data(*context)) {
            let routine = &self.bound.routine(context).routine;
            for (step, site) in steps(self.bound.routine(context)) {
                if row(step) == Some(DETAILS) {
                    acts.push(Act { context, line: step.line, construct: construct(DETAILS), unknown: None });
                }
                let Some(touch) = self.touches.at(context, site) else { continue };
                let changed = changed(step, touch);
                let path = self.path(context, step, touch);
                let is_own_part = !path.is_empty() && path.iter().all(|cell| own_parts.contains(cell));
                if is_own_part || !reads_positions && moves_the_position(routine, step) {
                    continue;
                }
                let cells = held.behind(changed);
                let (outside, inside): (Vec<_>, Vec<_>) =
                    cells.into_iter().filter_map(|cell| Some((cell, is_outside(zone, cell)?))).partition(|(_, is_outside)| *is_outside);
                let is_read = outside.iter().any(|(cell, _)| held.is_read(cell));
                if !is_read && !outside.iter().any(|(cell, _)| held.is_grown(cell)) {
                    continue;
                }
                let Some(construct) = self.changed_name(context, routine, step) else { continue };
                let unknown = if inside.is_empty() { (!is_read).then_some(OWN_DATA) } else { Some(NOT_KNOWN) };
                acts.push(Act { context, line: step.line, construct, unknown: unknown.map(Into::into) });
            }
        }

        acts
    }

    fn holds_data(&self, context: ContextId) -> bool {
        let class = &self.bound.routine(context).key.class;

        !matches!(self.owner(context), Code::Sdk) || class.as_ref().is_some_and(|class| class.starts_with(DATA_OF_THE_SDK))
    }

    fn parts_of_clones(&self, zone: &Zone) -> BTreeSet<&Cell> {
        let clones = zone.contexts().filter(|context| &*self.bound.routine(*context).routine.name == CLONE);
        let first =
            |context| steps(self.bound.routine(context)).filter(|(_, site)| site.block == 0).filter_map(move |(_, site)| self.touches.at(context, site));

        clones.flat_map(first).filter_map(|touch| touch.written.as_ref()).filter(|reached| reached.is_whole).flat_map(|reached| &reached.cells).collect()
    }

    fn path<'t>(&'t self, context: ContextId, step: &Step<Nothing>, touch: &'t Touch) -> &'t BTreeSet<Cell> {
        let Instruction::Compute(_, operands) = &step.instruction else { return &touch.read };
        let Some(Operand::Register(owner)) = operands.first() else { return &touch.read };
        let load = steps(self.bound.routine(context)).find(|(step, _)| step.into == Some(*owner));

        load.and_then(|(_, site)| self.touches.at(context, site)).map_or(&touch.read, |load| &load.read)
    }

    fn changed_name(&self, context: ContextId, routine: &Routine<Nothing>, step: &Step<Nothing>) -> Option<String> {
        match &step.instruction {
            Instruction::Store(place, _) | Instruction::Bind(place, _) | Instruction::Unset(place) => match &place.base {
                Base::Global(name) => global(name).filter(|_| !self.is_in_a_package(context)),
                _ => Some(written(routine, place)),
            },
            _ => row(step).map(construct),
        }
    }
}

fn changed<'a>(step: &Step<Nothing>, touch: &'a Touch) -> Vec<&'a Cell> {
    match &step.instruction {
        Instruction::Store(..) => touch.written.iter().flat_map(|written| &written.cells).collect(),
        Instruction::Bind(..) | Instruction::Unset(_) => {
            let cells = touch.written.iter().flat_map(|written| &written.cells).chain(&touch.read);

            cells.filter(|cell| !is_content_of_a_reference(cell)).collect()
        }
        Instruction::Compute(row, _) => {
            let is_receiver = touch.effect.as_ref().is_some_and(|effect| effect.writes == Writes::First) || changes_object(&row.name);

            touch.changed.iter().filter(|_| is_receiver).flat_map(|changed| &changed.cells).collect()
        }
        _ => vec![],
    }
}

fn moves_the_position(routine: &Routine<Nothing>, step: &Step<Nothing>) -> bool {
    let Instruction::Store(_, value) = &step.instruction else { return false };
    let mut value = value;
    while let Operand::Register(register) = value {
        let source = routine.blocks.iter().flat_map(|block| &block.steps).find(|step| step.into == Some(*register));
        let Some(Instruction::Compute(row, operands)) = source.map(|step| &step.instruction) else { return false };
        if let Some((function, Some(_))) = function_of(row) {
            return MOVES.contains(&function.name());
        }
        let Some(first) = operands.first() else { return false };
        value = first;
    }

    false
}

fn is_outside(zone: &Zone, cell: &Cell) -> Option<bool> {
    let function = match &cell.owner {
        Owner::Object(OUTSIDE) => return None,
        Owner::Object(site) => site.function,
        Owner::Given(origin) => match &origin.source {
            Source::Argument(function, _) => *function,
            Source::Step(site) | Source::Field(site, _) => site.function,
            Source::Input(..) | Source::Returned(_) | Source::Raised(_) | Source::Outside => return None,
        },
    };

    Some(!zone.has(function))
}

fn written(routine: &Routine<Nothing>, place: &Place<Nothing>) -> String {
    let Base::Slot(slot) = place.base else { return THE_DATA.into() };
    let field = |link: &Link| match link {
        Link::Field(Operand::Constant(Constant::Text(name))) => Some(format!("->{}", String::from_utf8_lossy(name))),
        _ => None,
    };
    let fields: String = place.links.iter().map_while(field).collect();

    format!("${}{fields}", routine.slots[slot])
}
