use super::context::ContextKey;
use super::language::Language;
use super::table::Values;
use crate::engine::{ContextId, Form};
use crate::graph::{Block, BlockId, Constant, End, FunctionId, Instruction, Key, Meaning, Nothing, Operand, Routine, Row, Site, Step};
use std::collections::{BTreeMap, BTreeSet};

pub const CONSTANT: &str = "constant";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CallSite {
    pub block: BlockId,
    pub step: usize,
}

#[derive(Debug)]
pub struct BoundRoutine {
    pub key: ContextKey,
    pub routine: Routine<Nothing>,
    pub origins: Vec<Vec<usize>>,
    pub reached: Vec<bool>,
    pub calls: BTreeMap<CallSite, BTreeSet<ContextId>>,
    pub defaults: BTreeMap<CallSite, BTreeSet<ContextId>>,
    pub outside: BTreeMap<CallSite, BTreeSet<ContextId>>,
    pub suspended: BTreeMap<CallSite, BTreeSet<ContextId>>,
    pub started_by_lost: BTreeSet<ContextId>,
    pub raises: BTreeSet<CallSite>,
    pub cut: BTreeMap<CallSite, Vec<Step<Nothing>>>,
    pub sites: Vec<Vec<Site>>,
    pub(super) asked: BTreeMap<CallSite, BTreeSet<Key>>,
}

#[derive(Debug)]
pub struct Bound {
    routines: Vec<BoundRoutine>,
}

impl Bound {
    pub(super) fn new<L: Language>(values: &Values<'_, L>, reached: &[(ContextId, BlockId)]) -> Self {
        let reached: BTreeSet<_> = reached.iter().copied().collect();
        let context = |index: usize| ContextId(u32::try_from(index).expect("fewer than 2^32 contexts"));

        Self { routines: (0..values.contexts.count()).map(|index| bind(values, context(index), &reached)).collect() }
    }

    pub fn routine(&self, context: ContextId) -> &BoundRoutine {
        &self.routines[context.0 as usize]
    }

    pub fn routines(&self) -> impl Iterator<Item = &BoundRoutine> {
        self.routines.iter()
    }
}

fn decided(step: Step<Nothing>, result: Option<&Constant>) -> Step<Nothing> {
    match (&step.instruction, result) {
        (Instruction::Compute(..), Some(constant)) => {
            let row = Row { number: usize::MAX, name: CONSTANT.into(), meaning: Meaning::Copy, fold: None, can_throw: false };

            Step { instruction: Instruction::Compute(row.into(), vec![Operand::Constant(constant.clone())]), ..step }
        }
        _ => step,
    }
}

fn bind<L: Language>(values: &Values<'_, L>, context: ContextId, reached: &BTreeSet<(ContextId, BlockId)>) -> BoundRoutine {
    let key = values.contexts.key(context).clone();
    let flow = &values.flows[&key.function];
    let source = &flow.routine;
    let (mut calls, mut defaults, mut suspended, mut raises) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new(), BTreeSet::new());
    let (mut asked, mut cut, mut sites) = (BTreeMap::new(), BTreeMap::new(), vec![]);
    let short = |number: usize| u32::try_from(number).expect("fewer than 2^32 steps");
    let mut registers = source.registers;
    let (mut blocks, mut origins) = (vec![], vec![]);
    for (id, block) in source.blocks.iter().enumerate() {
        let is_reached = reached.contains(&(context, id));
        let mut steps: Vec<Step<Nothing>> = vec![];
        let mut own_origins = vec![];
        let mut own_sites = vec![];
        let mut is_complete = is_reached;
        for (index, form) in flow.forms[id].iter().enumerate().take_while(|_| is_reached) {
            let place = (context, id, index);
            let own = match form {
                Form::Ready(step) => vec![step.clone()],
                Form::Late(_) => values.record.resolved.get(&place).cloned().unwrap_or_default(),
            };
            is_complete &= !own.is_empty();
            if let Some(keys) = values.record.asked.get(&place) {
                asked.insert(CallSite { block: id, step: steps.len() }, keys.clone());
            }
            let mut own = own.into_iter().enumerate();
            while let Some((part, step)) = own.next() {
                registers = registers.max(step.into.map_or(0, |into| into + 1));
                let site = Site { function: key.function, block: short(id), step: short(index), part: short(part) };
                let record = &values.record;
                for (from, to) in [(&record.calls, &mut calls), (&record.defaults, &mut defaults), (&record.suspended, &mut suspended)] {
                    if let Some(contexts) = from.get(&(context, site)).filter(|contexts| !contexts.is_empty()) {
                        to.insert(CallSite { block: id, step: steps.len() }, contexts.clone());
                    }
                }
                own_sites.push(site);
                if values.record.raises.contains(&(context, site)) {
                    raises.insert(CallSite { block: id, step: steps.len() });
                }
                let is_last = matches!(step.instruction, Instruction::Call(..) | Instruction::Compute(..)) && values.record.stops.contains(&(context, site));
                steps.push(decided(step, values.record.result(context, site)));
                own_origins.push(index);
                if is_last {
                    cut.insert(CallSite { block: id, step: steps.len() - 1 }, own.map(|(_, step)| step).collect());
                    is_complete = false;
                    break;
                }
            }
            if !is_complete {
                break;
            }
        }
        let site = Site { function: key.function, block: short(id), step: short(flow.forms[id].len()), part: 0 };
        if is_complete && values.record.raises.contains(&(context, site)) {
            raises.insert(CallSite { block: id, step: steps.len() });
        }
        let has_side = |truth| values.record.sides.contains(&(context, id, truth));
        let end = match block.end {
            End::Branch { then, otherwise, .. } if is_complete && has_side(true) != has_side(false) => End::Jump(if has_side(true) { then } else { otherwise }),
            _ if is_complete => block.end.clone(),
            _ => End::Exit(Operand::ABSENT),
        };
        origins.push(own_origins);
        sites.push(own_sites);
        blocks.push(Block { steps, end, line: block.line, handler: block.handler, error: block.error, abandon: block.abandon });
    }
    let routine = Routine {
        name: source.name.clone(),
        slots: source.slots.clone(),
        receiver: source.receiver,
        captures: source.captures.clone(),
        parameters: source.parameters.clone(),
        is_coroutine: source.is_coroutine,
        registers,
        blocks,
    };

    BoundRoutine {
        key,
        routine,
        origins,
        reached: (0..source.blocks.len()).map(|block| reached.contains(&(context, block))).collect(),
        calls,
        defaults,
        outside: outside(values, context, &sites),
        suspended,
        started_by_lost: values.started_by_lost.get(&context).cloned().unwrap_or_default(),
        raises,
        cut,
        sites,
        asked,
    }
}

fn outside<L: Language>(values: &Values<'_, L>, context: ContextId, sites: &[Vec<Site>]) -> BTreeMap<CallSite, BTreeSet<ContextId>> {
    let mut outside = BTreeMap::<CallSite, BTreeSet<ContextId>>::new();
    let first = Site { function: FunctionId(0), block: 0, step: 0, part: 0 };
    let own = values.record.outside.range((context, first)..).take_while(|((own, _), _)| *own == context);
    for ((_, site), contexts) in own.filter(|(_, contexts)| !contexts.is_empty()) {
        let block = usize::try_from(site.block).ok().filter(|block| *block < sites.len()).unwrap_or_default();
        let step = sites[block].iter().position(|own| own == site).unwrap_or(sites[block].len());
        outside.entry(CallSite { block, step }).or_default().extend(contexts);
    }

    outside
}
