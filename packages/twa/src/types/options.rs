use super::Types;
use super::bind::argument;
use super::environment::Environment;
use super::shape::{OperationId, StubOptions};
use super::syntax::{constant, single_assignment, single_return};
use crate::api::limits::{self, Attempts};
use crate::api::{self, retries};
use crate::ast::{Argument, Expr, Function, Hint, Node};
use crate::error::{Error, Result};
use std::rc::Rc;

const ABANDON: i64 = 2;
const RETRY_OPTIONS: &str = "Temporal\\Common\\RetryOptions";
pub(super) const DEEPEST_LEARNED: usize = 8;

impl<'a> Types<'a> {
    pub fn is_setter(&self, class: &str, name: &str) -> Result<bool> {
        if !name.starts_with("with") {
            return Ok(false);
        }
        if is_options_class(class) {
            return Ok(true);
        }
        if self.project.find(class)?.is_none() || self.project.method(class, name)?.is_some() {
            return Ok(false);
        }
        let lineage = self.project.lineage(class)?;
        let documented = lineage.iter().flat_map(|class| &class.doc_methods).find(|(method, _)| method.eq_ignore_ascii_case(name));
        Ok(matches!(documented, Some((_, Hint::Name(hint))) if ["self", "static", "$this"].contains(&hint.as_str()) || hint == class))
    }

    pub fn stub_options(&self, expression: Option<&Expr>, environment: &Rc<Environment>) -> Result<StubOptions> {
        let Some(expression) = expression else {
            return Ok(StubOptions::default());
        };
        match &expression.node {
            Node::Null => Ok(StubOptions::default()),
            Node::New { class, .. } | Node::StaticMethod { class, .. } if class.ends_with("\\LocalActivityOptions") => {
                Ok(StubOptions { local: true, ..StubOptions::default() })
            }
            Node::New { class, .. } | Node::StaticMethod { class, .. } if class.starts_with("Temporal\\") && class.ends_with("Options") => {
                Ok(StubOptions::default())
            }
            Node::Method { owner, name, arguments } if matches!(&owner.node, Node::Variable(this) if this == "this") && !name.starts_with("with") => {
                self.helper_options("static", name, arguments, expression, environment)
            }
            Node::StaticMethod { class, name, arguments } => self.helper_options(class, name, arguments, expression, environment),
            Node::Method { owner, name, arguments } => {
                let options = self.stub_options(Some(owner), environment)?;
                self.set_option(options, name, arguments, environment)
            }
            Node::Property { owner, name, .. } if matches!(&owner.node, Node::Variable(this) if this == "this") => {
                api::options::of_property(self, name, environment)?.ok_or_else(|| Error::at(&expression.at, "The options are not constant"))
            }
            Node::Variable(name) => match single_assignment(&environment.function, name) {
                Some(value) => self.stub_options(Some(value), environment),
                None => self.passed_options(name, environment).ok_or_else(|| Error::at(&expression.at, "The options are not constant")),
            },
            _ => Err(Error::at(&expression.at, "The options are not constant")),
        }
    }

    fn helper_options(&self, class: &str, name: &str, arguments: &[Argument], call: &Expr, environment: &Rc<Environment>) -> Result<StubOptions> {
        let Some(method) = self.resolved_method(class, name, environment)? else {
            return Err(Error::at(&call.at, "The options are not constant"));
        };
        let Some(returned) = single_return(&method) else {
            return Err(Error::at(&call.at, "The options are not constant"));
        };
        let called = self.call(&self.late_class(class, &method, environment)?, &method, arguments, environment)?;

        self.stub_options(Some(returned), &called)
    }

    pub(super) fn builder_options(&self, expression: &Expr, built: StubOptions, environment: &Rc<Environment>) -> Result<StubOptions> {
        if let Node::Method { owner, name, arguments } = &expression.node
            && let Some(class) = self.of(owner, environment)?.class
            && self.is_setter(&class, name)?
        {
            let options = self.builder_options(owner, built, environment)?;
            return self.set_option(options, name, arguments, environment);
        }
        if let Node::StaticMethod { class, name, arguments } = &expression.node
            && let Some((method, called)) = self.static_call(class, name, arguments, environment)?
        {
            let position = method.parameters.iter().position(|parameter| parameter.name.to_ascii_lowercase().ends_with("cancellationtype"));
            let built = match position.and_then(|position| argument(arguments, position, &method.parameters[position].name)) {
                Some(value) => self.set_option(built, "withCancellationType", &[Argument { name: None, value: value.clone() }], environment)?,
                None => built,
            };
            return match single_return(&method) {
                Some(returned) => self.builder_options(returned, built, &called),
                None => Ok(built),
            };
        }

        Ok(built)
    }

    pub fn static_call(
        &self,
        class: &str,
        name: &str,
        arguments: &[Argument],
        environment: &Rc<Environment>,
    ) -> Result<Option<(Rc<Function>, Rc<Environment>)>> {
        let Some(method) = self.resolved_method(class, name, environment)? else {
            return Ok(None);
        };
        let called = self.call(&self.late_class(class, &method, environment)?, &method, arguments, environment)?;

        Ok(Some((method, called)))
    }

    fn set_option(&self, mut options: StubOptions, name: &str, arguments: &[Argument], environment: &Rc<Environment>) -> Result<StubOptions> {
        let given = arguments.first().map(|value| constant(&value.value, &environment.function));
        let text = || match given.and_then(|value| self.project.text(value, environment.constant_scope(value)).ok()) {
            Some(text) if text.is_empty() => OperationId::Generated,
            Some(text) => OperationId::Explicit(text),
            None => OperationId::Unknown,
        };
        match name {
            "withActivityId" | "withWorkflowId" => options.id = text(),
            "withEndpoint" => options.endpoint = text(),
            "withService" => options.service = text(),
            _ => {}
        }
        if matches!(name, "withCancellationType" | "withChildWorkflowCancellationType") {
            let value = arguments.first().map(|argument| self.project.evaluate(&argument.value, environment.constant_scope(&argument.value))).transpose()?;
            options.cancellation = value.and_then(|value| value.get("value").cloned().unwrap_or(value).as_i64());
        }
        if name == "withParentClosePolicy" {
            options.is_abandoned = arguments.first().is_some_and(|argument| self.is_abandon(&argument.value, environment));
        }
        if name == "withRetryOptions" {
            let attempts = arguments.first().and_then(|argument| self.maximum_attempts(&argument.value, environment));
            options.attempts = attempts.flatten();
            options.unknown_attempts = attempts.is_none();
            options.limits.final_exceptions =
                given.map_or_else(Vec::new, |value| retries::final_exceptions(self.project, value, environment.constant_scope(value)));
            options.limits.attempts = Attempts::of(attempts);
        }
        if let (Some(name), Some(value)) = (limits::timeout_name(name), given) {
            options.limits.set(name, limits::duration(self.project, value, environment.constant_scope(value)));
        }

        Ok(options)
    }

    fn maximum_attempts(&self, expression: &Expr, environment: &Rc<Environment>) -> Option<Option<i64>> {
        match &expression.node {
            Node::Method { name, arguments, .. } if name == "withMaximumAttempts" => {
                let value = constant(arguments.first().map(|argument| &argument.value)?, &environment.function);
                self.project.evaluate(value, environment.constant_scope(value)).ok().and_then(|value| value.as_i64()).map(Some)
            }
            Node::Method { owner, .. } => self.maximum_attempts(owner, environment),
            Node::Variable(name) => self.maximum_attempts(single_assignment(&environment.function, name)?, environment),
            Node::New { class, .. } | Node::StaticMethod { class, .. } if class == RETRY_OPTIONS => Some(None),
            Node::StaticMethod { class, name, arguments } => {
                let (method, called) = self.static_call(class, name, arguments, environment).ok()??;
                self.maximum_attempts(single_return(&method)?, &called)
            }
            _ => None,
        }
    }

    pub fn lost_attempts(&self) -> usize {
        self.options.lost_attempts
    }

    pub fn fails(&self, name: &str) -> bool {
        self.options.failures.contains_key(name)
    }

    fn is_abandon(&self, policy: &Expr, environment: &Rc<Environment>) -> bool {
        let policy = match constant(policy, &environment.function) {
            Expr { node: Node::Property { owner, name, .. }, .. } if name == "value" => owner,
            policy => policy,
        };
        let policy = self.project.evaluate(policy, environment.constant_scope(policy)).ok();

        policy.map(|policy| policy.get("value").cloned().unwrap_or(policy)).is_some_and(|policy| policy == ABANDON)
    }
}

pub fn is_options_class(class: &str) -> bool {
    class.starts_with("Temporal\\") && class.ends_with("Options")
}
