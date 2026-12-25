mod claims;
mod client_in_workflow;
mod destructor;
mod dropped_promise;
mod effects;
mod environment;
mod handler_command;
mod hidden_call;
mod kit;
mod lost_message;
mod native_loop;
mod not_checked;
mod not_read;
mod output;
mod process_end;
mod query_state;
mod registered;
mod replay;
mod shared_state;
mod side_effect;
mod side_effect_command;
mod side_effect_failure;
mod side_effect_state;
mod stale_error;
mod stale_lock;
mod time_zone;
mod unbound_handler;
mod undeclared_input;
mod unused_generator;
mod validator_state;
mod version_not_awaited;

use kit::with_flow;
use twa_lint::{Finding, Report, checked};
use twa_php::index::Index;

const HEAD: &str = "<?php namespace Greetings\\Flow; use Temporal\\{Promise, Workflow}; use Temporal\\Workflow\\{Mutex, SignalMethod, UpdateMethod, WorkflowInterface, WorkflowMethod}; #[WorkflowInterface] class Flow {\n";

fn lint(name: &str, members: &str) -> Vec<String> {
    found(&with_flow(&format!("lint-{name}"), &format!("{HEAD}{members}")))
}

fn report(index: &Index) -> Report {
    checked(index, "Greetings\\Flow\\Flow").unwrap_or_else(|not_checked| panic!("{not_checked}")).expect("a workflow")
}

fn messages(index: &Index) -> Vec<&'static str> {
    report(index).findings.into_iter().map(|finding| finding.message).collect()
}

fn found(index: &Index) -> Vec<String> {
    report(index).findings.iter().map(shown).collect()
}

fn shown(finding: &Finding) -> String {
    let unknown = finding.unknown.as_ref().map(|unknown| format!(" through {unknown}")).unwrap_or_default();

    format!("{}: {} {}{unknown}", finding.line, finding.reason, finding.construct)
}
