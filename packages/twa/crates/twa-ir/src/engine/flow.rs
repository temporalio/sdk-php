use super::Live;
use crate::graph::{Base, Block, BlockId, FunctionId, Instruction, LateForm, Nothing, Place, Reach, Routine, Step};
use std::rc::Rc;

#[derive(Clone, Debug)]
pub enum Form<Late: LateForm> {
    Ready(Step<Nothing>),
    Late(Step<Late>),
}

#[derive(Debug)]
pub struct Flow<Late: LateForm> {
    pub function: FunctionId,
    pub routine: Rc<Routine<Late>>,
    pub live: Live,
    pub forms: Vec<Vec<Form<Late>>>,
    pub(super) ranks: Vec<usize>,
}

impl<Late: LateForm> Flow<Late> {
    pub fn new(function: FunctionId, routine: Rc<Routine<Late>>) -> Self {
        let successors: Vec<Vec<BlockId>> = routine.blocks.iter().map(|block| block.successors().collect()).collect();
        let order = order(&successors);
        let mut ranks = vec![usize::MAX; successors.len()];
        for (rank, block) in order.iter().enumerate() {
            ranks[*block] = rank;
        }

        Self { function, live: Live::new(&routine, &order), forms: routine.blocks.iter().map(forms).collect(), ranks, routine }
    }
}

fn order(successors: &[Vec<BlockId>]) -> Vec<BlockId> {
    let mut is_seen = vec![false; successors.len()];
    let mut order = vec![];
    let mut path = vec![(0, 0)];
    is_seen[0] = true;
    while let Some((block, position)) = path.last_mut() {
        match successors[*block].get(*position) {
            Some(&next) => {
                *position += 1;
                if !std::mem::replace(&mut is_seen[next], true) {
                    path.push((next, 0));
                }
            }
            None => {
                order.push(*block);
                path.pop();
            }
        }
    }
    order.reverse();

    order
}

fn forms<Late: LateForm>(block: &Block<Late>) -> Vec<Form<Late>> {
    let form = |step: &Step<Late>| match ready(&step.instruction) {
        Some(instruction) => Form::Ready(Step { into: step.into, instruction, line: step.line }),
        None => Form::Late(step.clone()),
    };

    block.steps.iter().map(form).collect()
}

fn ready<Late: LateForm>(instruction: &Instruction<Late>) -> Option<Instruction<Nothing>> {
    Some(match instruction {
        Instruction::Load(place, row) => Instruction::Load(ready_place(place)?, row.clone()),
        Instruction::Store(place, value) => Instruction::Store(ready_place(place)?, value.clone()),
        Instruction::Refer(place) => Instruction::Refer(ready_place(place)?),
        Instruction::Bind(place, cell) => Instruction::Bind(ready_place(place)?, cell.clone()),
        Instruction::Unset(place) => Instruction::Unset(ready_place(place)?),
        Instruction::Compute(row, operands) => Instruction::Compute(row.clone(), operands.clone()),
        Instruction::New(creation) => Instruction::New(creation.clone()),
        Instruction::Call(target, arguments) => Instruction::Call(target.clone(), arguments.clone()),
        Instruction::Unknown { kind, reason, reach } => Instruction::Unknown { kind: kind.clone(), reason: reason.clone(), reach: ready_reach(reach)? },
        Instruction::Late(_) => return None,
    })
}

fn ready_reach<Late: LateForm>(reach: &Reach<Late>) -> Option<Reach<Nothing>> {
    Some(match reach {
        Reach::Nothing => Reach::Nothing,
        Reach::Values(values) => Reach::Values(values.clone()),
        Reach::Places(values, places) => Reach::Places(values.clone(), places.iter().map(ready_place).collect::<Option<_>>()?),
        Reach::Frame => Reach::Frame,
    })
}

fn ready_place<Late: LateForm>(place: &Place<Late>) -> Option<Place<Nothing>> {
    let base = match &place.base {
        Base::Slot(slot) => Base::Slot(*slot),
        Base::Global(name) => Base::Global(name.clone()),
        Base::Value(value) => Base::Value(value.clone()),
        Base::Late(_) => return None,
    };

    Some(Place { base, links: place.links.clone() })
}
