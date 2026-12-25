use twa_ir::graph::{self, Nothing, Reach};
use twa_php::bind::Global;
use twa_php::late::{Base, ClassReference, Instruction, Late, LatePlace, Place, Routine, Step};

pub fn widened(step: &graph::Step<Nothing>) -> Step {
    let instruction = match &step.instruction {
        graph::Instruction::Load(place, row) => Instruction::Load(place_of(place), row.clone()),
        graph::Instruction::Store(place, value) => Instruction::Store(place_of(place), value.clone()),
        graph::Instruction::Refer(place) => Instruction::Refer(place_of(place)),
        graph::Instruction::Bind(place, cell) => Instruction::Bind(place_of(place), cell.clone()),
        graph::Instruction::Unset(place) => Instruction::Unset(place_of(place)),
        graph::Instruction::Compute(row, operands) => Instruction::Compute(row.clone(), operands.clone()),
        graph::Instruction::New(creation) => Instruction::New(creation.clone()),
        graph::Instruction::Call(target, arguments) => Instruction::Call(target.clone(), arguments.clone()),
        graph::Instruction::Unknown { kind, reason, .. } => Instruction::Unknown { kind: kind.clone(), reason: reason.clone(), reach: Reach::Frame },
        graph::Instruction::Late(nothing) => match *nothing {},
    };

    Step { into: step.into, instruction, line: step.line }
}

fn place_of(place: &graph::Place<Nothing>) -> Place {
    let base = match &place.base {
        graph::Base::Slot(slot) => Base::Slot(*slot),
        graph::Base::Value(value) => Base::Value(value.clone()),
        graph::Base::Global(name) => match Global::of(name) {
            Some(Global::Variable { name, .. }) => Base::Late(LatePlace::Permanent(name)),
            Some(Global::Field { class, name }) => {
                Base::Late(LatePlace::ClassField { class: ClassReference::Named(class), name: graph::Operand::text(&*name) })
            }
            Some(Global::Constant(_) | Global::File(_) | Global::ErrorHandler | Global::SavedErrorHandlers) | None => Base::Global(name.clone()),
        },
        graph::Base::Late(nothing) => match *nothing {},
    };

    Place { base, links: place.links.clone() }
}

pub fn plain(routine: &Routine) -> Routine {
    let mut routine = routine.clone();
    for step in routine.blocks.iter_mut().flat_map(|block| &mut block.steps) {
        if let Instruction::Late(Late::Access { instruction, .. }) = &step.instruction {
            step.instruction = (**instruction).clone();
        }
        if let Some(place) = place_mut(&mut step.instruction)
            && let Base::Late(LatePlace::Permanent(name)) = &mut place.base
            && let Some(Global::Variable { name: own, .. }) = Global::of(name)
        {
            *name = own;
        }
    }

    routine
}

fn place_mut(instruction: &mut Instruction) -> Option<&mut Place> {
    match instruction {
        Instruction::Load(place, _) | Instruction::Store(place, _) | Instruction::Refer(place) | Instruction::Bind(place, _) | Instruction::Unset(place) => {
            Some(place)
        }
        Instruction::Late(Late::Give(given)) => Some(&mut given.place),
        _ => None,
    }
}
