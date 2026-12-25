use super::builder::site;
use super::message::message;
use crate::workflow::{Message, Workflow};
use twa_ir::graph::FunctionId;
use twa_ir::value::{Atom, Content};
use twa_ir::values::Entry;
use twa_php::bind::{Bind, content};
use twa_php::index::class::Method;

pub const VALIDATOR: &str = "validator";
pub const QUERY: &str = "query";

const APART: [&str; 2] = [QUERY, VALIDATOR];

pub struct Handler<'w> {
    pub kind: &'static str,
    pub message: &'w Message,
    pub function: FunctionId,
}

pub fn handlers<'w>(bind: &Bind<'_>, kinds: &[(&'static str, &'w [Message])]) -> Vec<Handler<'w>> {
    let mut handlers = vec![];
    for (kind, messages) in kinds {
        for own in *messages {
            let mut handler = |kind, method: &Method| {
                let function = message(bind, method);
                handlers.push(Handler { kind, message: own, function });
            };
            handler(kind, &own.handler);
            if let Some(validator) = &own.validator {
                handler(VALIDATOR, validator);
            }
        }
    }

    handlers
}

pub fn entries(bind: &Bind<'_>, workflow: &Workflow, main: FunctionId, handlers: &[Handler<'_>]) -> Vec<Entry> {
    let class = workflow.class.name();
    let object = Content::atom(Atom::Object(site(bind, main, class), class.clone()));
    let handler = |handler: &Handler<'_>| {
        let arguments = std::iter::once(object.clone()).chain(hints(&handler.message.handler)).collect();

        Entry { function: handler.function, receiver: None, arguments, is_apart: APART.contains(&handler.kind) }
    };

    std::iter::once(Entry { function: main, receiver: None, arguments: hints(&workflow.input).collect(), is_apart: false })
        .chain(handlers.iter().map(handler))
        .collect()
}

fn hints(method: &Method) -> impl Iterator<Item = Content> {
    method.signature.parameters.iter().map(|parameter| content(parameter.hint.as_ref().map(|hint| method.scope.hint(hint)).as_ref()))
}
