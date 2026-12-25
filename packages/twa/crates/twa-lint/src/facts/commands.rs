use super::zone::{Act, Zone, row, steps};
use super::{Facts, Owner, construct};
use twa_ir::engine::ContextId;
use twa_ir::graph::{End, Site};
use twa_temporal::sdk;

const SCOPES: [&str; 3] = ["Temporal\\Workflow::async", "Temporal\\Workflow::asyncDetached", "Temporal\\Workflow\\CancellationScopeInterface::cancel"];
const WAIT: &str = "yield";

impl Facts<'_> {
    pub fn commands(&self, zone: &Zone) -> Vec<Act> {
        let mut acts = vec![];
        for context in zone.contexts() {
            for (step, site) in steps(self.bound.routine(context)) {
                if let Some(name) = row(step).filter(|name| self.is_command(context, site, name)) {
                    acts.push(Act { context, line: step.line, construct: construct(name), unknown: None });
                }
            }
        }
        for context in zone.starts().flat_map(|start| self.handler(start)) {
            let blocks = &self.bound.routine(context).routine.blocks;
            let waits = blocks.iter().filter(|block| matches!(block.end, End::Suspend { .. })).map(|block| block.line);
            let other = waits.filter(|line| !acts.iter().any(|act| act.context == context && act.line == *line));
            let waits: Vec<_> = other.map(|line| Act { context, line, construct: WAIT.into(), unknown: None }).collect();
            acts.extend(waits);
        }

        acts
    }

    fn is_command(&self, context: ContextId, site: Site, name: &str) -> bool {
        let effect = self.touches.at(context, site).and_then(|touch| touch.effect.as_ref());

        SCOPES.contains(&name) || sdk::method(name).is_some_and(|method| method.awaits) || effect.is_some_and(|effect| effect.sends.is_some())
    }

    fn handler(&self, start: ContextId) -> Vec<ContextId> {
        match self.owner(start) {
            Owner::Made => self.bound.routine(start).calls.values().flatten().copied().collect(),
            _ => vec![start],
        }
    }
}
