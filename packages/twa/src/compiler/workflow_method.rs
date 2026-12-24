use super::{Compiler, unsupported};
use crate::api::{self, facade};
use crate::ast::{Argument, At, Expr, Node};
use crate::error::Result;
use crate::routine::Frame;
use crate::types::Type;
use std::rc::Rc;

impl<'a> Compiler<'a> {
    pub(super) fn workflow_method(&mut self, name: &str, arguments: &[Argument], kind: &Type, frame: &Rc<Frame>, at: &At) -> Result<String> {
        for argument in arguments.iter().filter(|argument| is_options(&argument.value)) {
            self.check_dropped(&argument.value, frame)?;
        }
        match facade::translation(name) {
            Some(translate) => translate(self, &api::Call { at, name, arguments }, kind, frame),
            None => unsupported(at, format_args!("call Workflow::{name}()")),
        }
    }

    pub(crate) fn unknown_result(&mut self, arguments: &[Argument], frame: &Rc<Frame>) -> Result<String> {
        self.opaque(&arguments.iter().map(|argument| &argument.value).filter(|value| !is_options(value)).collect::<Vec<_>>(), frame)
    }
}

fn is_options(expression: &Expr) -> bool {
    match &expression.node {
        Node::Method { owner, .. } => is_options(owner),
        Node::New { class, .. } | Node::StaticMethod { class, .. } => class.ends_with("Options"),
        _ => false,
    }
}
