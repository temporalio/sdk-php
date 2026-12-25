use super::{Compiler, NULL, WORKFLOW_OBJECT, unsupported};
use crate::api::{self};
use crate::ast::{Argument, At, Expr, Node};
use crate::error::{Error, Result};
use crate::library::LIBRARY;
use crate::routine::Frame;
use crate::tla;
use crate::types::{Kind, Type, is_mutex};
use std::rc::Rc;

impl<'a> Compiler<'a> {
    pub(super) fn suspend(&mut self, value: Option<&Expr>, frame: &Rc<Frame>, at: &At) -> Result<String> {
        self.writable(at)?;
        let kind = value.map_or_else(|| Ok(Kind::Null.into()), |value| self.expression_type(value, &frame.environment))?;
        self.yielded = value.map_or(std::ptr::null(), |value| value as *const Expr);
        let waits_for_mutex = is_mutex(&kind) && !kind.nullable;
        let value = match value {
            Some(mutex) if waits_for_mutex => api::mutex::wait(self, mutex, frame, at)?,
            Some(value) => self.expression(value, frame)?,
            None => NULL.into(),
        };
        let is_awaited = kind.is(&[Kind::Promise, Kind::Scope, Kind::Deferred, Kind::Generator]);
        let is_unknown = kind.is(&[Kind::Mixed, Kind::Ambiguous, Kind::Closure]);
        if kind.kind == Kind::Never {
            return Ok(value);
        }
        if kind.is_opaque() && self.types.is_awaitable(&kind)? {
            return unsupported(at, "yield of a value that the model does not know");
        }
        let may_be_null = is_awaited && kind.nullable;
        if is_unknown || is_mutex(&kind) && !waits_for_mutex || may_be_null && kind.element.as_ref().is_some_and(|element| element.kind == Kind::Object) {
            return unsupported(at, format_args!("yield of the type {}", kind.kind));
        }
        let mode = match kind.kind {
            Kind::Promise | Kind::Deferred => "promise",
            Kind::Scope => "scope",
            Kind::Generator => "generator",
            Kind::Object if waits_for_mutex => "promise",
            _ => "value",
        };
        if mode == "promise" && kind.element.as_ref().is_some_and(|element| holds_object(element)) {
            return unsupported(at, "object in an array that a promise gives");
        }
        let hydrated = match (&kind.element, &kind.class) {
            (Some(element), _) if mode != "promise" || element.kind != Kind::Object => None,
            (Some(element), Some(operation)) => Some((element.class.clone().unwrap_or_default(), operation.clone())),
            (Some(_), None) => return unsupported(at, "object as the result of a call"),
            (None, _) => None,
        };

        let given = value.clone();
        let value = match mode {
            _ if waits_for_mutex => format!("{value}.promise"),
            "promise" => self.promise(value, &kind),
            "scope" => format!("{value}.scope"),
            _ => value,
        };
        let (value, hydrated) = match hydrated {
            Some((class, operation)) => {
                let promise = self.slot(frame, "promise");
                self.store_promise(&promise, &value, at)?;
                (self.load_promise(&promise), Some((class, operation, promise)))
            }
            None => (value, None),
        };
        let or_value = |kind: String, other: &str| if may_be_null { format!("(IF {given} = Null THEN {other} ELSE {kind})") } else { kind };
        let into = self.slot(frame, "t");
        let next = self.next(frame, at);
        let catch = self.catch.clone();
        let fields = vec![
            ("kind", or_value(tla::string(mode), "\"value\"")),
            ("value", or_value(value, NULL)),
            ("next", tla::string(&next)),
            ("into", tla::string(&tla::identifier(&into.slot))),
            ("catch", tla::string(&catch)),
        ];
        self.finish("yield", fields, &[&next, &catch], &next, at)?;
        if let Some((class, operation, promise)) = hydrated {
            self.hydrate_result(&class, &operation, &promise, &into, frame, at)?;
        }

        Ok(self.load(&into))
    }

    pub(super) fn delegate(&mut self, value: &Expr, leaves: bool, frame: &Rc<Frame>) -> Result<String> {
        if self.types.of(value, &frame.environment)?.kind == Kind::Array {
            let list = Argument { name: None, value: value.clone() };
            return self.inline_method(LIBRARY, &self.project.method_at(&value.at, LIBRARY, "each")?, WORKFLOW_OBJECT.into(), &[list], frame, &value.at);
        }
        if let Node::Method { owner, name, arguments } = &value.node {
            let kind = self.types.of(owner, &frame.environment)?;
            if let (Kind::Object, Some(class)) = (kind.kind, &kind.class) {
                let method = self.project.called_method(&value.at, &frame.environment.scope, class, name)?;
                if !method.is_generator() {
                    return unsupported(&value.at, "yield from a method that is not a generator");
                }
                let owner = self.receiver(owner, name, kind.nullable, frame, &value.at)?;
                let environment = self.types.call(class, &method, arguments, &frame.environment)?;
                return self.inline_function(environment, owner, arguments, leaves, frame, &value.at);
            }
        }
        if let Node::Invoke { callee, arguments } = &value.node {
            return self.delegate_to_closure(callee, arguments, frame, &value.at);
        }

        unsupported(&value.at, "yield from")
    }

    fn delegate_to_closure(&mut self, callee: &Expr, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
        let kind = self.types.of(callee, &frame.environment)?;
        if kind.closures.is_empty() || kind.nullable {
            return Err(Error::at(at, "The called closure is not known"));
        }
        if !kind.closures.iter().all(|closure| closure.function.is_generator()) {
            return unsupported(at, "yield from a closure that is not a generator");
        }
        let closure = self.expression(callee, frame)?;
        let is_split = kind.closures.len() > 1 || self.splits(arguments, frame);
        let closure = self.hold(closure, is_split, frame, at)?;

        self.dispatch(&kind.closures, &closure, arguments, frame, at)
    }
}

pub(super) fn holds_object(kind: &Type) -> bool {
    kind.kind == Kind::Array && kind.element.as_ref().is_some_and(|element| element.kind == Kind::Object || holds_object(element))
}
