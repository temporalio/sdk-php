use crate::checker::Model;
use crate::graph::Program;
use crate::read::routines;
use std::rc::Rc;
use twa_ir::effect::{Effect, Throws};
use twa_ir::engine::ContextId;
use twa_ir::graph::{Meaning, Name, Row};
use twa_ir::value::Content;
use twa_model::export::{Entry, export};
use twa_model::sdk;
use twa_model::table::{Forms, Places, Table, Text};

const WORLD: &str = include_str!("../worlds/small.tla");

const REMAINDER: &str = "remainder";
const REMAINDER_ERROR: &str = "(IF {1} = Opaque THEN Opaque ELSE IF {1} = 0 THEN Throwable(\"DivisionByZeroError\", \"Modulo by zero\", Null) ELSE Null)";

const UNSTEADY: &str = "unsteady";

const ROWS: [(&str, &str, Meaning); 10] = [
    ("add", "{0} + {1}", Meaning::Other),
    ("less", "{0} < {1}", Meaning::Less),
    ("length", "Len({0})", Meaning::Other),
    ("at", "{0}[{1} + 1]", Meaning::Item),
    ("list", "{*}", Meaning::List),
    ("value", "{0}", Meaning::Copy),
    (REMAINDER, "IF {1} = Opaque THEN Opaque ELSE {0} % {1}", Meaning::Other),
    ("steady", "{0}", Meaning::Other),
    (UNSTEADY, "{0}", Meaning::Other),
    ("not", "(IF {0} = Opaque THEN Opaque ELSE ~{0})", Meaning::Not),
];
struct Small;

impl Table for Small {
    fn text(&self, row: &Row) -> Option<Text> {
        ROWS.get(row.number).map(|text| Text { value: text.1, error: row.can_throw.then_some(REMAINDER_ERROR), risk: None })
    }

    fn is_lasting(&self, row: &Row) -> bool {
        &*row.name != UNSTEADY
    }

    fn public_fields(&self, _: &str) -> Vec<Name> {
        vec![]
    }

    fn forms(&self) -> Forms {
        Forms {
            places: Places {
                read_key: "{0}[{1}]",
                write_key: "[{0} EXCEPT ![{1}] = {2}]",
                append: "Append({0}, {1})",
                remove_key: "{0}",
                read_field: "{0}[{1}]",
            },
            absent: "\"nothing\"",
            list: "{0}",
            new_list: "{*}",
            payload: "{0}",
        }
    }
}

fn row(name: &str) -> Rc<Row> {
    let own = || {
        let number = ROWS.iter().position(|row| row.0 == name).unwrap_or(ROWS.len());
        let meaning = ROWS.get(number).map_or(Meaning::Other, |row| row.2);

        Rc::new(Row { number, name: name.into(), meaning, fold: None, can_throw: name == REMAINDER })
    };

    sdk::row(name).unwrap_or_else(own)
}

fn effect(row: &Row) -> Effect {
    Effect { throws: if row.can_throw { Throws::Any } else { Throws::Nothing }, ..Effect::pure(Content::any()) }
}

pub fn model(name: &str, graph: &str, argument: &str, checks: &str) -> Model {
    let program = Program::new(routines(graph, row), effect);
    let bound = program.engine("", &[0]).bound();
    let entry = Entry { kind: "workflow", condition: String::new(), context: ContextId(0), arguments: vec![argument.into()] };
    let program = format!("---- MODULE Program ----\nEXTENDS PhpValues, Graph\n\n{}====\n", export(&bound, &[entry], &Small));

    Model::with_files(name, WORLD.replacen("@CHECKS@", checks, 1), "Program.tla", &program)
}
