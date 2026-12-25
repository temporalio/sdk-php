use super::super::Bind;
use super::AS_TEXT;
use crate::language::{Function, Types};
use twa_ir::graph::Constant;
use twa_ir::value::Content;
use twa_ir::values::{Gives, HiddenCall};

const COUNTS: [&str; 2] = ["count", "sizeof"];
const ITERATES: [&str; 3] = ["iterator_apply", "iterator_count", "iterator_to_array"];
const WRITES_VALUES: [&str; 4] = ["fprintf", "printf", "sprintf", "strval"];
const COMPARES_ITEMS: [&str; 2] = ["array_search", "in_array"];
const WRITES_ITEMS: [&str; 13] = [
    "array_combine",
    "array_diff",
    "array_fill_keys",
    "array_intersect",
    "array_unique",
    "implode",
    "join",
    "preg_replace",
    "str_ireplace",
    "str_replace",
    "strtr",
    "vprintf",
    "vsprintf",
];
const ENCODES: &str = "json_encode";
const SERIALIZES: &str = "serialize";

impl Bind<'_> {
    pub(super) fn hidden_in_function(&self, function: Function, operands: &[Content]) -> Vec<HiddenCall> {
        let name = function.name();
        let on_first = |method, gives| self.hidden(0, operands, method, gives).into_iter().chain(self.hidden_in_items(0, operands, method));
        let mut calls: Vec<_> = self.hidden_in_receiver(function, operands).collect();
        match name {
            ENCODES => calls.extend(on_first("jsonSerialize", Gives::Operand)),
            SERIALIZES => {
                calls.extend(on_first("__serialize", Gives::Operand));
                calls.extend(on_first("__sleep", Gives::Nothing));
            }
            _ if COUNTS.contains(&name) => calls.extend(self.hidden(0, operands, "count", Gives::Result)),
            _ if ITERATES.contains(&name) => calls.extend(self.hidden_iteration(0, operands)),
            _ if COMPARES_ITEMS.contains(&name) => calls.extend(self.hidden_in_search(operands)),
            _ => {
                let writes_items = WRITES_ITEMS.contains(&name);
                calls.extend((0..operands.len()).filter(|_| writes_items).filter_map(|position| self.hidden_in_items(position, operands, AS_TEXT)));
                calls.extend(self.hidden_in_text(function, operands));
            }
        }

        calls
    }

    fn hidden_in_text(&self, function: Function, operands: &[Content]) -> impl Iterator<Item = HiddenCall> {
        let first = usize::from(function.has_receiver());
        let writes_values = WRITES_VALUES.contains(&function.name());
        let takes_text = move |position: &usize| {
            let types = function.parameter(position - first).map_or(Types::NONE, |parameter| parameter.declared.types);

            types.has(Types::TEXT) && (writes_values || !types.has(Types::OBJECT))
        };

        (first..operands.len()).filter(takes_text).filter_map(|position| self.hidden(position, operands, AS_TEXT, Gives::Operand))
    }

    fn hidden_in_search(&self, operands: &[Content]) -> Vec<HiddenCall> {
        let is_strict = operands.get(2).is_some_and(|strict| *strict == Content::constant(Constant::Bool(true)));
        let is_text = |content: &Content| Types::of(content).has(Types::TEXT);
        let [wanted, list, ..] = operands else { return vec![] };
        let items = list.array().map(|shape| shape.get(None, &mut vec![]).content);
        let as_wanted = (!is_strict && items.is_some_and(|items| is_text(&items))).then(|| self.hidden(0, operands, AS_TEXT, Gives::Nothing));
        let as_item = (!is_strict && is_text(wanted)).then(|| self.hidden_in_items(1, operands, AS_TEXT));

        [as_wanted, as_item].into_iter().flatten().flatten().collect()
    }
}
