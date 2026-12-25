use super::entry::received;
use super::expression::mentions_this;
use super::handler_home::{Home, handler_environment};
use super::routine::Initialization;
use super::{Compiler, Creation, NULL, OPAQUE, VALIDATOR, unsupported};
use crate::ast::{Argument, At, Expr, Function, Hint, Node};
use crate::error::Result;
use crate::prelude::from_callable;
use crate::routine::Frame;
use crate::tla;
use crate::types::{ENCODED_VALUES, Environment, Kind, Type, VALUES_INTERFACE, argument};
use serde_json::Value;
use std::rc::Rc;

const RESERVED: &str = "__temporal_";

pub(super) struct Registered<'v> {
    pub(super) kind: &'static str,
    pub(super) name: &'v str,
    pub(super) arguments: &'v [Value],
    pub(super) is_dynamic: bool,
}

impl<'a> Compiler<'a> {
    pub fn register(&mut self, kind: &'static str, is_dynamic: bool, arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
        if frame.environment.class != self.workflow {
            return unsupported(at, "registration of a handler in an object that is not the workflow");
        }
        self.writable(at)?;
        let label = if kind == "query" { "queryType" } else { "name" };
        let name = match argument(arguments, 0, label).filter(|_| !is_dynamic) {
            None => None,
            Some(name) => {
                if self.types.of(name, &frame.environment)?.kind != Kind::String {
                    return unsupported(at, "registration of a handler with a name that the model does not know");
                }
                let known = self.project.text(name, frame.environment.constant_scope(name)).ok();
                if known.as_ref().is_some_and(|known| known.starts_with(RESERVED)) {
                    return unsupported(at, format_args!("registration of a handler with a name that starts with {RESERVED}"));
                }
                Some((self.expression(name, frame)?, known))
            }
        };
        let position = usize::from(!is_dynamic);
        let Some(handler) = argument(arguments, position, "handler") else {
            return unsupported(at, "registration without a handler");
        };
        let validator = argument(arguments, position + 1, "validator").filter(|validator| !matches!(validator.node, Node::Null));
        let (handlers, validators) = if kind == "query" {
            (self.query_site(name.as_ref().and_then(|(_, known)| known.clone()), is_dynamic, handler, frame)?, tla::sequence([]))
        } else {
            let options = self.types.options;
            let messages = if kind == "signal" { &options.signals } else { &options.updates };
            let known = name.as_ref().and_then(|(_, known)| known.as_ref());
            let deliveries: Vec<_> = crate::model::variants(messages).filter(|(name, _)| known.is_none_or(|known| known == *name)).collect();
            let mut handlers = vec![];
            let mut validators = vec![];
            for (name, arguments) in deliveries {
                let delivery = Registered { kind, name, arguments, is_dynamic };
                let entry = |closure: String| tla::record(&[("message", crate::model::message(name, arguments)), ("closure", closure)]);
                handlers.push(entry(self.registered(handler, &delivery, frame)?));
                if let Some(validator) = validator {
                    validators.push(entry(self.registered(validator, &Registered { kind: VALIDATOR, ..delivery }, frame)?));
                }
            }
            (tla::sequence(handlers), tla::sequence(validators))
        };
        let called = if is_dynamic { format!("dynamic{}{}", kind[..1].to_uppercase(), &kind[1..]) } else { kind.into() };
        let name = name.map_or_else(|| NULL.into(), |(name, _)| name);
        let operation = vec![("kind", tla::string(&called)), ("name", name), ("handlers", handlers), ("validators", validators)];
        self.call("register", operation, frame, at)?;

        Ok(OPAQUE.into())
    }

    fn registered(&mut self, callback: &Expr, delivery: &Registered, frame: &Rc<Frame>) -> Result<String> {
        let at = &callback.at;
        match from_callable(callback) {
            Some(Node::Closure(function)) => {
                let mut values = vec!["c".to_string()];
                for name in self.captures(&function, Some(frame))? {
                    values.push(self.captured(&name, &function, frame, at)?);
                }
                let home = self.closure_home(delivery.is_dynamic, frame);
                self.registered_routine(&function, values, delivery, &home, Some(frame), at)
            }
            Some(Node::MethodReference { owner, name }) => {
                let method = self.handler_method(&owner, &name, delivery.is_dynamic, frame, at)?;
                let values = ["0".to_string()].into_iter().chain(method.owner).collect();
                self.registered_routine(&method.function, values, delivery, &method.home, None, at)
            }
            _ => {
                let kind = self.types.of(callback, &frame.environment)?;
                if kind.kind != Kind::Closure || kind.nullable || kind.closures.is_empty() {
                    return unsupported(at, "handler that the model does not know");
                }
                let closure = self.expression(callback, frame)?;
                let mut cases = vec![];
                for creation in self.creations(&kind, at)? {
                    let (function, home) = self.created_handler(&creation, delivery.is_dynamic, at);
                    let (_, captures, entry, creator) = creation;
                    let mut values = vec![if creator.is_some() { "given.up".to_string() } else { "0".into() }];
                    let captures = captures.iter().filter(|_| creator.is_some() || home.has_owner);
                    values.extend(captures.map(|name| format!("given.vars.{}", tla::identifier(name))));
                    let routine = self.registered_routine(&function, values, delivery, &home, creator.as_ref(), at)?;
                    cases.push(format!("given.pc = {} -> {routine}", tla::string(&entry)));
                }
                Ok(format!("(LET given == {closure} IN CASE {})", cases.join(" [] ")))
            }
        }
    }

    fn start_registration(&mut self, function: &Rc<Function>, kind: &'static str, at: &At) -> Result<()> {
        let active = (Rc::as_ptr(function), kind);
        if self.registering.contains(&active) {
            return unsupported(at, "handler that registers itself");
        }
        self.registering.push(active);

        Ok(())
    }

    fn end_registration(&mut self) {
        self.registering.pop();
    }

    fn registered_routine(
        &mut self,
        function: &Rc<Function>,
        mut values: Vec<String>,
        delivery: &Registered,
        home: &Home,
        creator: Option<&Rc<Frame>>,
        at: &At,
    ) -> Result<String> {
        let environment = self.registered_environment(function, delivery, home, creator, at)?;
        values.extend(self.registered_values(function, delivery, &home.scope)?);
        let named = [Value::String(delivery.name.into())];
        let arguments = if delivery.is_dynamic { &named } else { delivery.arguments };
        let initialization = Initialization {
            class: &home.class,
            handler: function,
            arguments,
            constructs: false,
            swallows: delivery.kind != VALIDATOR,
            wraps: !delivery.is_dynamic,
        };
        self.start_registration(function, delivery.kind, at)?;
        let library_call = self.library_call.take();
        let is_plain = delivery.is_dynamic && delivery.kind == VALIDATOR;
        let routine = self.routine(environment, creator, true, home.has_owner, (!is_plain).then_some(&initialization));
        self.library_call = library_call;
        self.end_registration();

        Ok(format!("{}({})", routine?, values.join(", ")))
    }

    pub(super) fn registered_environment(
        &self,
        function: &Rc<Function>,
        delivery: &Registered,
        home: &Home,
        creator: Option<&Rc<Frame>>,
        at: &At,
    ) -> Result<Rc<Environment>> {
        if function.is_static && mentions_this(function) {
            return unsupported(at, "$this in a static closure");
        }
        if !self.keeps_private_members(function, delivery, creator)? {
            return unsupported(at, "handler that uses a private member of a parent class, because the SDK binds it to the class of the workflow");
        }
        let input = Rc::new(received(delivery.kind, function, delivery.arguments));
        let parameters = if delivery.is_dynamic {
            let needed = function.parameters.iter().skip(2).any(|parameter| parameter.default.is_none() && !parameter.variadic);
            let accepts = |position: usize, names: &[&str]| {
                function.parameters.get(position).is_none_or(|parameter| {
                    !parameter.variadic && parameter.hint.as_ref().is_none_or(|hint| matches!(hint, Hint::Name(name) if names.contains(&name.as_str())))
                })
            };
            if needed || !accepts(0, &["string", "mixed"]) || !accepts(1, &[VALUES_INTERFACE, ENCODED_VALUES, "mixed"]) {
                return unsupported(at, "dynamic handler with parameters that are not the name and the values of the message");
            }
            let kinds = [Kind::String.into(), Type::input(Some(Rc::new(delivery.arguments.to_vec())))];
            function.parameters.iter().map(|parameter| parameter.name.clone()).zip(kinds).collect()
        } else {
            self.entry_parameters(function, delivery.arguments)?
        };
        let keeps_references = delivery.is_dynamic
            || creator.is_none_or(|creator| {
                let function = &creator.environment.function;
                function.is_generator() && self.main.as_ref().is_some_and(|main| Rc::ptr_eq(main, function))
            });
        if !keeps_references && function.uses.iter().any(|item| item.by_reference) {
            return unsupported(at, "by-reference capture in a handler that the workflow method does not create, because each call gets its own copy");
        }
        let environment = handler_environment(function, home, creator, parameters);
        environment.input.replace(Some(input));

        Ok(environment)
    }

    pub(super) fn registered_values(&mut self, function: &Function, delivery: &Registered, scope: &str) -> Result<Vec<String>> {
        if !delivery.is_dynamic {
            return self.entry_values(&self.workflow.clone(), function, delivery.arguments);
        }
        let mut values = vec![tla::string(delivery.name), OPAQUE.into()];
        for parameter in function.parameters.iter().skip(2) {
            values.push(match &parameter.default {
                Some(default) => self.constant(default, scope)?,
                None => tla::sequence([]),
            });
        }
        values.truncate(function.parameters.len());

        Ok(values)
    }

    pub(super) fn creations(&self, kind: &Type, at: &At) -> Result<Vec<Creation>> {
        let mut created = vec![];
        for environment in &kind.closures {
            let Some(literal) = self.literals.iter().find(|literal| Rc::ptr_eq(&literal.function, &environment.function)) else {
                return unsupported(at, "registration of a closure before the code that creates it");
            };
            for (entry, creator) in literal.entries.iter().zip(&literal.creators) {
                created.push((environment.clone(), literal.captures.clone(), entry.clone(), creator.clone()));
            }
        }

        Ok(created)
    }

    pub(super) fn uses_private(&self, function: &Function, scope: &str) -> Result<bool> {
        let mut names = vec![];
        for statement in &function.body {
            statement.any(&mut |node| {
                match node {
                    Node::Property { name, .. } | Node::Method { name, .. } | Node::StaticMethod { name, .. } => names.push(name.clone()),
                    Node::Closure(_) => names.push(String::new()),
                    _ => {}
                }
                false
            });
        }
        let Some(class) = self.project.find(scope)? else { return Ok(true) };
        let is_private = |name: &String| {
            name.is_empty()
                || class.properties.iter().any(|property| property.name == *name && property.is_private)
                || class.methods.iter().any(|method| method.name.eq_ignore_ascii_case(name) && method.is_private)
        };

        Ok(names.iter().any(is_private))
    }
}
