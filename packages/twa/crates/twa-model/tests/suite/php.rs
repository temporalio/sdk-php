use std::rc::Rc;
use twa_ir::effect::{Effect, Throws};
use twa_ir::graph::{Meaning, Name, Row};
use twa_ir::value::Content;
use twa_model::table::{Forms, Places, Table, Text};

const ROWS: [(&str, Meaning, &str); 28] = [
    ("value", Meaning::Copy, "Initialized({0})"),
    ("quiet", Meaning::Copy, "Initialized({0})"),
    ("raw", Meaning::Copy, "{0}"),
    ("copy", Meaning::Copy, "{0}"),
    ("array", Meaning::List, "List({*})"),
    ("+", Meaning::Other, "{0} + {1}"),
    ("<=", Meaning::LessOrEqual, "KnownNegation(KnownLess({1}, {0}))"),
    ("<", Meaning::Less, "KnownLess({0}, {1})"),
    ("!", Meaning::Not, "KnownNegation({0})"),
    ("bool", Meaning::Truth, "KnownTruth({0})"),
    ("size", Meaning::Other, "Size({0})"),
    ("item_at", Meaning::Other, "ItemAt({0}, {1})"),
    ("key_at", Meaning::Other, "{0}[{1}].key"),
    ("is_a", Meaning::Other, "IsA({0}, {1}, Subclasses)"),
    ("is_null", Meaning::Other, "KnownIdentical({0}, Null)"),
    ("Throwable::getPrevious", Meaning::Other, "{0}.previous"),
    ("chain_errors", Meaning::Other, "Chained({0}, {1})"),
    ("===", Meaning::Same, "KnownIdentical({0}, {1})"),
    ("!==", Meaning::Other, "KnownNegation(KnownIdentical({0}, {1}))"),
    ("map", Meaning::Map, "<<Entry({0}, {1}), Entry({2}, {3})>>"),
    ("none", Meaning::Other, "<<>>"),
    ("first", Meaning::Other, "First({0})"),
    ("without_first", Meaning::Other, "WithoutFirst({0})"),
    ("in_array()", Meaning::Other, "\\E item \\in DOMAIN {1} : Same({1}[item].value, {0})"),
    ("range()", Meaning::Other, "RangeArray({0}, {1})"),
    ("array_fill_keys()", Meaning::Other, "FillKeys({0}, {1})"),
    ("array_keys()", Meaning::Other, "KnownKeys({0})"),
    ("array_slice()", Meaning::Other, "KnownSlice({0}, {1}, {2})"),
];

const FUNCTIONS_THAT_CAN_THROW: [&str; 3] = ["array_filter()", "count()", "trap()"];
const FUNCTIONS: [&str; 3] = ["class_of", "sprintf()", "Throwable::getMessage"];

pub struct Php;

pub fn row(name: &str) -> Rc<Row> {
    if let Some(number) = ROWS.iter().position(|row| row.0 == name) {
        return Rc::new(Row { number, name: name.into(), meaning: ROWS[number].1, fold: None, can_throw: false });
    }
    let can_throw = FUNCTIONS_THAT_CAN_THROW.contains(&name);
    assert!(can_throw || FUNCTIONS.contains(&name), "{name} is not in the test table");

    Rc::new(Row { number: ROWS.len(), name: name.into(), meaning: Meaning::Other, fold: None, can_throw })
}

pub fn effect(row: &Row) -> Effect {
    let result = match row.meaning {
        Meaning::LessOrEqual | Meaning::Not | Meaning::Same => Content::bool(),
        _ => Content::any(),
    };

    Effect { throws: if row.can_throw { Throws::Any } else { Throws::Nothing }, ..Effect::pure(result) }
}

impl Table for Php {
    fn text(&self, row: &Row) -> Option<Text> {
        ROWS.get(row.number).map(|row| Text::new(row.2))
    }

    fn public_fields(&self, class: &str) -> Vec<Name> {
        let fields: &[&str] = match class {
            "Temporal\\Samples\\Nexus\\Service\\HelloInput" => &["message", "language"],
            "ClusterManagerInput" => &["state", "testContinueAsNew"],
            "ClusterManagerState" => &["clusterStarted", "clusterShutdown", "nodes", "jobsAssigned"],
            "ClusterManagerResult" => &["count", "count1"],
            "ClusterManagerAssignNodesToJobResult" => &["nodesAssigned"],
            "FindBadNodesInput" => &["nodesToCheck"],
            "AssignNodesToJobInput" | "UnassignNodesForJobInput" => &["nodes", "jobName"],
            _ => &[],
        };

        fields.iter().map(|field| (*field).into()).collect()
    }

    fn forms(&self) -> Forms {
        Forms {
            places: Places {
                read_key: "Element({0}, {1})",
                write_key: "WithElement({0}, {1}, {2})",
                append: "WithLast({0}, {1})",
                remove_key: "Without({0}, {1})",
                read_field: "Element({0}, {1})",
            },
            absent: "Uninitialized",
            list: "Values({0})",
            new_list: "List({*})",
            payload: "Payload({s}, {0}, PublicFields)",
        }
    }
}
