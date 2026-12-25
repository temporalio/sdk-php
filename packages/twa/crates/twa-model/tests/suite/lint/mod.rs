mod claims;
mod dropped_promise;
mod effects;
mod environment;
mod lost_message;
mod not_checked;
mod not_read;
mod process_end;
mod replayed;
mod shared_state;
mod side_effect;
mod stale_lock;
mod unbound_handler;
mod workflow_init;

use crate::sdk::model::with_flow;
use twa_model::lint;
use twa_model::lint::Report;
use twa_model::workflow::Workflow;
use twa_php::index::Index;

const HEAD: &str = "<?php namespace Greetings\\Flow; use Temporal\\{Promise, Workflow}; use Temporal\\Workflow\\{Mutex, SignalMethod, UpdateMethod, WorkflowInterface, WorkflowMethod}; #[WorkflowInterface] class Flow {\n";

fn lint(name: &str, members: &str) -> Vec<String> {
    found(&with_flow(&format!("lint-{name}"), &format!("{HEAD}{members}")))
}

fn report(index: &Index) -> Report {
    let workflow = Workflow::of(index, "Greetings\\Flow\\Flow").unwrap_or_else(|missing| panic!("{missing}")).expect("a workflow");

    lint::lint(index, &workflow)
}

fn messages(index: &Index) -> Vec<&'static str> {
    report(index).findings.into_iter().map(|finding| finding.message).collect()
}

fn found(index: &Index) -> Vec<String> {
    let found = report(index).findings.into_iter().map(|finding| {
        let unknown = finding.unknown.map(|unknown| format!(" through {unknown}")).unwrap_or_default();

        format!("{}: {} {}{unknown}", finding.line, finding.reason, finding.construct)
    });

    found.collect()
}
