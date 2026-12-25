use crate::language::{Operator, function_of};
use twa_ir::graph::Row;

const RUNNERS: [&str; 26] = [
    "array_all",
    "array_any",
    "array_diff_uassoc",
    "array_diff_ukey",
    "array_filter",
    "array_find",
    "array_find_key",
    "array_intersect_uassoc",
    "array_intersect_ukey",
    "array_map",
    "array_reduce",
    "array_udiff",
    "array_udiff_assoc",
    "array_udiff_uassoc",
    "array_uintersect",
    "array_uintersect_assoc",
    "array_uintersect_uassoc",
    "array_walk",
    "array_walk_recursive",
    "forward_static_call",
    "forward_static_call_array",
    "iterator_apply",
    "preg_replace_callback",
    "uasort",
    "uksort",
    "usort",
];

const SORTS: [&str; 3] = ["uasort", "uksort", "usort"];
const GIVES_SUSPENDED: [&str; 4] = ["generator::current", "generator::send", "generator::throw", "iterator_to_array"];

pub(super) fn callbacks(row: &Row, count: usize) -> Vec<usize> {
    let Some((function, written)) = function_of(row) else { return vec![] };
    let runs = if written.is_some() { &SORTS[..] } else { &RUNNERS[..] };

    if runs.contains(&function.name()) { (0..count).filter(|position| function.is_callback(*position, count)).collect() } else { vec![] }
}

pub(super) fn gives_suspended(row: &Row) -> bool {
    let is_function = || function_of(row).is_some_and(|(function, written)| written.is_none() && GIVES_SUSPENDED.contains(&function.name()));

    Operator::of(row) == Some(Operator::Spread) || is_function()
}
