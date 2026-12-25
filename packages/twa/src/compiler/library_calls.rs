use super::{CONSTRUCTOR, Compiler, constant_interval, place};
use crate::api::info::{ATTRIBUTE_KEY, is_getter};
use crate::ast::{Argument, At, Expr, Node};
use crate::error::Result;
use crate::model::LibraryCall;
use crate::php::{Takes, facts};
use crate::project::short_name;
use crate::routine::Frame;
use crate::types::Kind;
use crate::types::NUMBER;
use crate::types::PROMISE;
use crate::types::WORKFLOW;
use crate::types::function::is_known_function;
use std::rc::Rc;

impl Compiler<'_> {
    pub(super) fn record_library_call(&mut self, expression: &Expr, frame: &Rc<Frame>) -> Result<()> {
        let is_known = constant_interval(expression).is_some();
        match self.library_call_name(expression, frame)?.filter(|_| !is_known) {
            Some(call) => self.list_library_call(call, &expression.at),
            None => Ok(()),
        }
    }

    pub(super) fn list_library_call(&mut self, call: String, at: &At) -> Result<()> {
        let at = self.shown(at);
        if self.project.is_in_the_sdk(at)? {
            return Ok(());
        }
        let claim = format!("the call of {call} in {} raises no PHP error", place(at));
        let call = LibraryCall { call, file: at.file.to_string(), line: at.line };
        if !self.library_calls.contains(&call) {
            self.library_calls.push(call);
            self.assumed_calls.add(&claim);
        }

        Ok(())
    }

    fn library_call_name(&self, expression: &Expr, frame: &Rc<Frame>) -> Result<Option<String>> {
        let (class, name) = match &expression.node {
            Node::Function { name, fallback, arguments } => {
                let name = self.project.function(&expression.at, name, fallback.as_deref())?;
                let is_read = match facts(&name).is_known() {
                    true => arguments.is_empty() || is_known_function(&name) && self.fits_the_arguments(&name, arguments, frame)?,
                    false => self.project.has_conditional_function(&name),
                };
                return Ok((!is_read).then(|| format!("{name}()")));
            }
            Node::StaticMethod { class, name, .. } if self.is_foreign(class, frame)? && ![ATTRIBUTE_KEY, PROMISE, WORKFLOW].contains(&class.as_str()) => {
                (class.clone(), name.as_str())
            }
            Node::New { class, .. } if self.types.of(expression, &frame.environment)?.is_opaque() => (class.clone(), CONSTRUCTOR),
            Node::Method { owner, name, .. } => {
                let holder = self.expression_type(owner, &frame.environment)?;
                if holder.kind != Kind::Opaque || self.types.is_context(&holder) || is_getter(&holder, name) {
                    return Ok(None);
                }
                (holder.class.unwrap_or_default(), name.as_str())
            }
            _ => return Ok(None),
        };
        if self.project.is_own(&class) {
            return Ok(None);
        }
        let class = short_name(&class);

        Ok(Some(if name == CONSTRUCTOR { format!("new {class}()") } else { format!("{class}::{name}()") }))
    }

    pub(super) fn fits_the_arguments(&self, name: &str, arguments: &[Argument], frame: &Rc<Frame>) -> Result<bool> {
        if arguments.iter().any(|argument| argument.name.is_some() || matches!(argument.value.node, Node::Unpack(_))) {
            return Ok(false);
        }
        if let Some(takes) = facts(name).takes() {
            return self.fits_takes(name, takes, arguments, frame);
        }
        let accepted: &[&str] = match name {
            "abs" | "min" | "max" | "intdiv" => &["int", "float", NUMBER],
            _ => &["array"],
        };
        for (_, argument) in arguments.iter().enumerate().filter(|(position, _)| !accepts_any(name, *position)) {
            let value = self.types.of(&argument.value, &frame.environment)?;
            if value.kind == Kind::Opaque && !value.class.as_deref().is_some_and(|class| accepted.contains(&class)) {
                return Ok(false);
            }
        }

        Ok(true)
    }
}

pub(super) fn accepts_any(name: &str, position: usize) -> bool {
    let is_type_test = matches!(name, "is_null" | "is_array" | "is_string" | "is_int" | "is_bool");

    is_type_test && position == 0 || facts(name).takes().is_some_and(|takes| takes.get(position) == Some(&Takes::Any))
}
