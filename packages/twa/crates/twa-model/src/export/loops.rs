use std::collections::{BTreeMap, BTreeSet};
use twa_ir::graph::{BlockId, End, Nothing, Routine};

pub(super) struct Loops {
    members: BTreeMap<BlockId, BTreeSet<BlockId>>,
}

impl Loops {
    pub fn new(routine: &Routine<Nothing>) -> Self {
        let mut before: BTreeMap<BlockId, Vec<BlockId>> = BTreeMap::new();
        let mut is_open = vec![false; routine.blocks.len()];
        let mut is_seen = vec![false; routine.blocks.len()];
        let mut backs = vec![];
        let mut path = vec![(0, successors(routine, 0))];
        is_seen[0] = true;
        is_open[0] = true;
        while let Some((block, pending)) = path.last_mut() {
            let block = *block;
            let Some(next) = pending.pop() else {
                is_open[block] = false;
                path.pop();
                continue;
            };
            before.entry(next).or_default().push(block);
            if is_open[next] {
                backs.push((block, next));
            }
            if !std::mem::replace(&mut is_seen[next], true) {
                is_open[next] = true;
                path.push((next, successors(routine, next)));
            }
        }
        let mut members: BTreeMap<BlockId, BTreeSet<BlockId>> = BTreeMap::new();
        for (last, head) in backs {
            let own = members.entry(head).or_insert_with(|| [head].into());
            let mut pending = vec![last];
            while let Some(block) = pending.pop() {
                if own.insert(block) {
                    pending.extend(before.get(&block).into_iter().flatten());
                }
            }
        }

        Self { members }
    }

    pub fn exit(&self, block: BlockId, successors: [BlockId; 2]) -> Option<(BlockId, usize)> {
        let own = self.members.iter().filter(|(_, members)| members.contains(&block));
        let (head, members) = own.min_by_key(|(_, members)| members.len())?;
        match successors.map(|next| members.contains(&next)) {
            [true, false] => Some((*head, 0)),
            [false, true] => Some((*head, 1)),
            _ => None,
        }
    }

    pub fn can_go_round_in_one_task(&self, routine: &Routine<Nothing>, head: BlockId) -> bool {
        let members = &self.members[&head];
        let mut seen = BTreeSet::new();
        let mut pending = vec![head];
        while let Some(block) = pending.pop() {
            if matches!(routine.blocks[block].end, End::Suspend { .. }) {
                continue;
            }
            for next in successors(routine, block).into_iter().filter(|next| members.contains(next)) {
                if next == head {
                    return true;
                }
                if seen.insert(next) {
                    pending.push(next);
                }
            }
        }

        false
    }

    pub fn iter(&self) -> impl Iterator<Item = (BlockId, &BTreeSet<BlockId>)> {
        self.members.iter().map(|(head, members)| (*head, members))
    }

    pub fn has(&self, head: BlockId, block: BlockId) -> bool {
        self.members[&head].contains(&block)
    }
}

fn successors(routine: &Routine<Nothing>, block: BlockId) -> Vec<BlockId> {
    routine.blocks[block].end.successors().into_iter().chain(routine.blocks[block].handler).collect()
}
