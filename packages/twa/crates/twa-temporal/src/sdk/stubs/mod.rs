mod activity;
mod child;
mod continue_as_new;
mod external;
mod nexus;
mod ordered;
mod workflow;

use super::internal::THROW;
use super::method;
use crate::declared::Interface;
use crate::sdk::takes::Take;
use std::rc::Rc;
use twa_ir::graph::Constant;
use twa_php::index::Index;
use twa_php::index::class::Method;

pub use ordered::{ordered, wrong_arguments};

pub const CONTRACT: &str = "contract";

const NAMESPACE: &str = "Temporal\\Internal\\Workflow\\";

type Call = fn(&Interface<'_>, &str) -> Option<Called>;

pub struct Called {
    pub method: &'static method::Method,
    pub takes: Vec<Take>,
    pub handler: Option<Rc<Method>>,
}

pub fn called(index: &Index, proxy: &str, contract: &str, name: &str) -> Option<Called> {
    call_of(proxy)?(&Interface::of(index, contract)?, name)
}

pub fn is_proxy(class: &str) -> bool {
    call_of(class).is_some()
}

fn call_of(proxy: &str) -> Option<Call> {
    Some(match proxy.strip_prefix(NAMESPACE)? {
        "ActivityProxy" => activity::called,
        "ChildWorkflowProxy" => child::called,
        "ContinueAsNewProxy" => continue_as_new::called,
        "ExternalWorkflowProxy" => external::called,
        "NexusServiceProxy" => nexus::called,
        _ => return None,
    })
}

impl Called {
    fn new(own: &method::Method, takes: Vec<Take>, handler: Option<Rc<Method>>) -> Option<Self> {
        Some(Self { method: method(own.name)?, takes, handler })
    }

    fn wrong(message: &str) -> Option<Self> {
        Some(Self { method: method(THROW)?, takes: vec![text("BadMethodCallException"), text(message)], handler: None })
    }
}

fn text(text: &str) -> Take {
    Take::Constant(Constant::text(text))
}
