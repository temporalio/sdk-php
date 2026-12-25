use super::operators::Operator;
use twa_ir::graph::Row;

const IDENTITIES: [&str; 2] = ["spl_object_hash", "spl_object_id"];
const KEYED_BY_THE_FIRST: [&str; 4] = ["array_combine", "array_count_values", "array_fill_keys", "array_flip"];
const ASKS_FOR_A_KEY: [&str; 2] = ["array_key_exists", "key_exists"];
const KEEPS_ITEMS: [&str; 6] = ["array_combine", "array_filter", "array_merge", "array_reverse", "array_unique", "array_values"];
const GIVES_KEYS: [&str; 6] = ["array_flip", "array_key_first", "array_key_last", "array_keys", "array_search", "key"];
const READS_KEYS: [&str; 9] = ["http_build_query", "json_encode", "krsort", "ksort", "print_r", "serialize", "uksort", "var_dump", "var_export"];
const DROPS_KEYS: [&str; 13] =
    ["array_pop", "array_shift", "array_values", "count", "current", "end", "next", "prev", "reset", "rsort", "shuffle", "sort", "usort"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Identity {
    Item,
    Key,
    #[default]
    Number,
    Content,
}

pub fn is_an_identity(function: &str) -> bool {
    IDENTITIES.contains(&function)
}

impl Identity {
    pub fn after(self, row: &Row, position: usize) -> Self {
        match self {
            Self::Number => of_a_number(row, position),
            Self::Key => of_a_key(row),
            Self::Item | Self::Content => self,
        }
    }
}

fn of_a_number(row: &Row, position: usize) -> Identity {
    let name = &*row.name;
    match Operator::of(row) {
        Some(Operator::Map) if position.is_multiple_of(2) => Identity::Key,
        Some(Operator::WithElement) if position == 1 => Identity::Key,
        Some(
            Operator::Array
            | Operator::Claimed
            | Operator::Converted
            | Operator::Copy
            | Operator::ItemAt
            | Operator::Items
            | Operator::Map
            | Operator::Offset
            | Operator::Spread
            | Operator::Typed
            | Operator::WithElement
            | Operator::WithLast,
        ) => Identity::Number,
        None if position == 0 && KEYED_BY_THE_FIRST.contains(&name) => Identity::Key,
        None if position == 0 && ASKS_FOR_A_KEY.contains(&name) => Identity::Item,
        None if KEEPS_ITEMS.contains(&name) => Identity::Number,
        _ => Identity::Content,
    }
}

fn of_a_key(row: &Row) -> Identity {
    let name = &*row.name;
    match Operator::of(row) {
        Some(Operator::KeyAt) => Identity::Number,
        Some(Operator::Count | Operator::ItemAt) => Identity::Item,
        None if GIVES_KEYS.contains(&name) => Identity::Number,
        None if READS_KEYS.contains(&name) => Identity::Content,
        None if DROPS_KEYS.contains(&name) => Identity::Item,
        _ => Identity::Key,
    }
}
