#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Takes {
    Any,
    Key,
    Text,
    Texts,
    List,
    Integer,
    Positive,
    Format,
}

use Takes::{Any, Format, Integer, Key, List, Positive, Text, Texts};

const TAKES: [(&str, &[Takes]); 22] = [
    ("array_chunk", &[List, Positive]),
    ("array_fill_keys", &[Texts, Any]),
    ("array_is_list", &[List]),
    ("array_key_exists", &[Key, List]),
    ("array_key_first", &[List]),
    ("array_key_last", &[List]),
    ("array_slice", &[List, Integer, Integer]),
    ("array_sum", &[Texts]),
    ("array_unique", &[Texts]),
    ("end", &[List]),
    ("implode", &[Text, Texts]),
    ("in_array", &[Any, List, Any]),
    ("mb_strlen", &[Text]),
    ("range", &[Integer, Integer]),
    ("reset", &[List]),
    ("sprintf", &[Format]),
    ("str_contains", &[Text, Text]),
    ("str_starts_with", &[Text, Text]),
    ("strlen", &[Text]),
    ("strtolower", &[Text]),
    ("strtoupper", &[Text]),
    ("trim", &[Text, Text]),
];

pub(super) fn takes(name: &str) -> Option<&'static [Takes]> {
    TAKES.iter().find(|(other, _)| *other == name).map(|(_, takes)| *takes)
}
