use super::body::Body;
use super::exception::{Exceptions, Raised};
use super::inline::inline;
use super::last::method;
use super::sources::Sources;
use super::writes::Others;
use crate::table::{Forms, Table};
use std::collections::{BTreeMap, BTreeSet};
use twa_ir::engine::ContextId;
use twa_ir::graph::FunctionId;
use twa_ir::values::Bound;

pub(super) struct Model<'a> {
    pub table: &'a dyn Table,
    pub forms: Forms,
    pub bodies: BTreeMap<ContextId, Body>,
    pub entries: BTreeSet<ContextId>,
    pub raised: Raised,
    pub sources: Sources,
}

impl<'a> Model<'a> {
    pub fn new(bound: &Bound, table: &'a dyn Table, constants: BTreeMap<ContextId, Vec<Option<String>>>, exceptions: Option<&Exceptions>) -> Self {
        let conditions = conditions(bound);
        let others = Others::new(bound, table);
        let entries: BTreeSet<_> = constants.keys().copied().collect();
        let mut raised = Raised::default();
        let mut sources = Sources::default();
        let mut bodies = BTreeMap::new();
        let mut pending: Vec<_> = constants.keys().copied().collect();
        while let Some(context) = pending.pop() {
            if bodies.contains_key(&context) || context.0 as usize >= bound.routines().count() {
                continue;
            }
            let is_called = bound.routines().flat_map(|own| own.calls.values()).any(|contexts| contexts.contains(&context));
            let constants = constants.get(&context).filter(|_| !is_called).map_or(&[] as &[Option<String>], Vec::as_slice);
            let mut routine = inline(bound, context, table, &mut sources);
            if let Some(exceptions) = exceptions.filter(|_| !conditions.contains(&context)) {
                let own = exceptions.raise(&mut routine, context, entries.contains(&context), table, &sources);
                raised.has_exceptions |= own.has_exceptions;
                raised.silent.extend(own.silent);
            }
            let body = Body::new(context, routine, table, conditions.contains(&context), constants, &others, &sources);
            pending.extend(body.functions());
            bodies.insert(context, body);
        }

        Self { table, forms: table.forms(), bodies, entries, raised, sources }
    }

    pub fn closure(&self, function: FunctionId, captures: &[String]) -> String {
        self.bodies.get(&ContextId(function.0)).map_or_else(|| "Opaque".into(), |body| body.creation(captures))
    }
}

fn conditions(bound: &Bound) -> BTreeSet<ContextId> {
    let mut conditions = BTreeSet::new();
    for own in bound.routines() {
        for (site, contexts) in &own.calls {
            if method(&own.routine.blocks[site.block].steps[site.step]).is_some_and(|method| method.awaits) {
                conditions.extend(contexts);
            }
        }
    }

    conditions
}
