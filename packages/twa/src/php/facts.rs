use super::callback_loops::{self, CallbackLoop};
use super::effects;
use super::moves::{self, Elements};
use super::order::{self, Order};
use super::takes::{self, Takes};
use std::collections::HashMap;
use std::sync::OnceLock;

const TABLE: &str = include_str!(concat!(env!("OUT_DIR"), "/php_functions.txt"));
const LAST_CALLBACKS: [(&str, usize); 10] = [
    ("array_diff_uassoc", 1),
    ("array_diff_ukey", 1),
    ("array_intersect_uassoc", 1),
    ("array_intersect_ukey", 1),
    ("array_udiff", 1),
    ("array_udiff_assoc", 1),
    ("array_udiff_uassoc", 2),
    ("array_uintersect", 1),
    ("array_uintersect_assoc", 1),
    ("array_uintersect_uassoc", 2),
];
const GIVES_ELEMENTS: [&str; 6] = ["array_chunk", "array_fill_keys", "array_slice", "array_unique", "end", "reset"];
const LATER_CALLBACKS: [&str; 10] = [
    "header_register_callback",
    "ob_start",
    "register_shutdown_function",
    "register_tick_function",
    "sapi_windows_set_ctrl_handler",
    "set_error_handler",
    "set_exception_handler",
    "spl_autoload_register",
    "spl_autoload_unregister",
    "unregister_tick_function",
];

#[derive(Clone, Copy)]
pub struct Place {
    pub position: usize,
    pub name: &'static str,
    has_rest: bool,
}

struct Row {
    name: &'static str,
    result: &'static str,
    is_known: bool,
    is_pure: bool,
    written: Vec<Place>,
    callbacks: Vec<Place>,
    lists_of_callbacks: Vec<Place>,
}

pub struct Facts<'n> {
    name: &'n str,
    row: Option<&'static Row>,
}

pub fn facts(name: &str) -> Facts<'_> {
    static ROWS: OnceLock<HashMap<&str, Row>> = OnceLock::new();
    let rows = ROWS.get_or_init(|| TABLE.lines().filter_map(row).collect());

    Facts { name, row: rows.get(name.to_ascii_lowercase().as_str()) }
}

impl Facts<'_> {
    fn is(&self, name: &str) -> bool {
        self.row.is_some_and(|row| row.name == name)
    }

    pub fn is_known(&self) -> bool {
        self.row.is_some_and(|row| row.is_known)
    }

    pub fn result(&self) -> Option<&'static str> {
        self.row.map(|row| row.result)
    }

    pub fn written(&self, arguments: usize) -> Vec<Place> {
        let places = self.row.into_iter().flat_map(|row| &row.written);

        places.flat_map(|place| place.positions(arguments).map(|position| Place { position, ..*place })).collect()
    }

    pub fn can_write(&self) -> bool {
        !self.is_known() || self.row.is_some_and(|row| !row.written.is_empty())
    }

    pub fn writes(&self, position: usize) -> bool {
        !self.is_known() || self.written(position + 1).iter().any(|place| place.position == position)
    }

    pub fn has_no_effect(&self, arguments: usize) -> bool {
        self.row.is_some_and(|row| row.is_pure) && !(0..arguments).any(|position| self.writes(position))
    }

    pub fn has_callback(&self) -> bool {
        !self.callbacks(usize::MAX).is_empty()
    }

    pub fn callbacks(&self, arguments: usize) -> Vec<Place> {
        let last = LAST_CALLBACKS.iter().find(|(name, _)| self.is(name)).map_or(0, |(_, count)| *count);
        let from_the_end =
            (1..=last).rev().filter_map(|distance| arguments.checked_sub(distance)).map(|position| Place { position, name: "", has_rest: false });

        self.row.into_iter().flat_map(|row| row.callbacks.iter().chain(&row.lists_of_callbacks)).copied().chain(from_the_end).collect()
    }

    pub fn runs_its_callback_now(&self) -> bool {
        self.is_known() && !LATER_CALLBACKS.iter().any(|name| self.is(name))
    }

    pub fn has_a_list_of_callbacks(&self) -> bool {
        self.row.is_some_and(|row| !row.lists_of_callbacks.is_empty())
    }

    pub fn elements(&self, arguments: usize) -> Option<Elements> {
        moves::elements(self.name).filter(|elements| *elements == Elements::Joined || arguments <= 1)
    }

    pub fn order(&self) -> Option<Order> {
        order::order(self.name)
    }

    pub fn callback_loop(&self) -> Option<&'static CallbackLoop> {
        callback_loops::callback_loop(self.name)
    }

    pub fn takes(&self) -> Option<&'static [Takes]> {
        takes::takes(self.name)
    }

    pub fn gives_elements(&self) -> bool {
        GIVES_ELEMENTS.contains(&self.name)
    }

    pub fn effect(&self) -> Option<&'static str> {
        effects::category(self.name)
    }
}

impl Place {
    fn positions(&self, arguments: usize) -> std::ops::Range<usize> {
        self.position..if self.has_rest { arguments } else { self.position + 1 }
    }
}

fn row(line: &'static str) -> Option<(&'static str, Row)> {
    let mut columns = line.split(' ');
    let (name, result) = (columns.next()?, columns.next()?);
    let (is_known, is_pure) = (columns.next()? == "known", columns.next()? == "pure");
    let marked = |mark: char| columns.clone().filter_map(|column| place(column.strip_prefix(mark)?)).collect();

    Some((name, Row { name, result, is_known, is_pure, written: marked('&'), callbacks: marked('@'), lists_of_callbacks: marked('*') }))
}

fn place(text: &'static str) -> Option<Place> {
    let (position, name) = text.split_once(':')?;
    let first = position.trim_end_matches('+');

    Some(Place { position: first.parse().ok()?, name, has_rest: first != position })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn function_that_changes_its_argument_has_an_effect() {
        let changing = ["array_push", "array_shift", "array_splice", "array_unshift", "array_multisort"];

        assert_eq!(changing.map(|name| (name, facts(name).has_no_effect(1))), changing.map(|name| (name, false)));
    }

    #[test]
    fn optional_argument_that_the_function_changes_is_an_effect() {
        assert_eq!([3, 4].map(|arguments| facts("str_replace").has_no_effect(arguments)), [true, false]);
    }

    #[test]
    fn function_that_moves_elements_tells_which_elements_stay() {
        assert!(facts("array_shift").elements(1) == Some(Elements::AllButTheFirst));
        assert!(facts("array_pop").elements(1) == Some(Elements::AllButTheLast));
        assert!(facts("array_reverse").elements(1) == Some(Elements::Reversed));
        assert!(facts("array_merge").elements(3) == Some(Elements::Joined));
    }

    #[test]
    fn second_argument_of_a_function_that_moves_elements_makes_the_result_unknown() {
        assert!(facts("array_reverse").elements(2).is_none());
        assert!(facts("array_keys").elements(2).is_none());
    }
}
