mod answers;
mod arguments;
mod block;
mod body;
mod call;
mod claims;
mod cleanup;
mod condition;
mod cut;
mod exception;
mod frame;
mod guess;
mod inline;
mod last;
mod layout;
mod loops;
mod model;
mod names;
mod open;
mod own;
mod place;
mod program;
mod question;
mod raise;
mod rename;
mod risk;
mod scope;
mod skip;
mod sources;
mod step;
mod thread;
mod tree;
mod watch;
mod writes;

pub(crate) use names::{object, text as quoted};

use crate::table::Table;
use claims::claims;
use cleanup::{cleanups, unknown_cleanups};
use exception::Exceptions;
use model::Model;
use std::collections::{BTreeMap, BTreeSet};
use twa_ir::engine::ContextId;
use twa_ir::values::Bound;

pub const MODULE: &str = include_str!("Graph.tla");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub kind: &'static str,
    pub condition: String,
    pub context: ContextId,
    pub arguments: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Program {
    pub text: String,
    pub cleanups: BTreeMap<String, String>,
    pub unknown_cleanups: BTreeSet<String>,
    pub claims: BTreeSet<String>,
    pub raises: bool,
    pub silent: BTreeSet<String>,
}

pub fn export(bound: &Bound, entries: &[Entry], table: &dyn Table) -> String {
    program(bound, entries, table, false).text
}

pub fn program(bound: &Bound, entries: &[Entry], table: &dyn Table, with_exceptions: bool) -> Program {
    let updates = entries.iter().filter(|entry| entry.kind == "update").map(|entry| entry.context).collect();
    let exceptions = with_exceptions.then(|| Exceptions::new(bound, table, updates));
    let model = Model::new(bound, table, constants(entries), exceptions.as_ref());

    Program {
        text: model.text(entries),
        cleanups: model.bodies.values().filter(|body| !body.is_condition).flat_map(|body| cleanups(body, &model.sources)).collect(),
        unknown_cleanups: model.bodies.values().filter(|body| !body.is_condition).flat_map(|body| unknown_cleanups(body, &model.sources)).collect(),
        claims: claims(model.bodies.values()),
        raises: model.raised.has_exceptions,
        silent: model.raised.silent,
    }
}

fn constants(entries: &[Entry]) -> BTreeMap<ContextId, Vec<Option<String>>> {
    let mut constants = BTreeMap::<_, Vec<_>>::new();
    for entry in entries {
        let own = constants.entry(entry.context).or_insert_with(|| entry.arguments.iter().cloned().map(Some).collect());
        for (constant, argument) in own.iter_mut().zip(&entry.arguments) {
            constant.take_if(|constant| constant != argument);
        }
    }

    constants
}
