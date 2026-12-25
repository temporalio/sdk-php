use crate::graph::{BlockId, End};
use crate::values::BoundRoutine;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Join {
    Block(BlockId),
    Return,
    Never,
}

pub fn join_after(own: &BoundRoutine, block: BlockId) -> Join {
    let count = own.routine.blocks.len();
    let index = |join| match join {
        Join::Block(block) => block,
        Join::Return => count,
        Join::Never => count + 1,
    };
    let next: Vec<Vec<usize>> = own
        .routine
        .blocks
        .iter()
        .map(|block| match &block.end {
            End::Return(_) => vec![index(Join::Return)],
            End::Throw(_) | End::Exit(_) => vec![index(Join::Never)],
            end => end.successors(),
        })
        .chain([vec![index(Join::Never)], vec![]])
        .collect();
    let all: BTreeSet<usize> = (0..next.len()).collect();
    let mut after: Vec<_> = (0..next.len()).map(|own| if next[own].is_empty() { BTreeSet::from([own]) } else { all.clone() }).collect();
    let mut has_changed = true;
    while has_changed {
        has_changed = false;
        for own in (0..next.len()).rev().filter(|own| !next[*own].is_empty()) {
            let mut common = next[own].iter().map(|next| after[*next].clone()).reduce(|first, second| &first & &second).unwrap_or_default();
            common.insert(own);
            has_changed |= common != after[own];
            after[own] = common;
        }
    }
    let nearest = after[block].iter().filter(|own| **own != block).max_by_key(|own| after[**own].len());

    match nearest {
        Some(own) if *own < count => Join::Block(*own),
        Some(own) if *own == count => Join::Return,
        _ => Join::Never,
    }
}
