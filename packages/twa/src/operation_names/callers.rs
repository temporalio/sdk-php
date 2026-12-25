use super::origins::{Origins, Search};
use crate::ast::{Argument, Expr, Function, Node, Shape, Statement};
use crate::compiler::CONSTRUCTOR;
use crate::types::{Environment, argument, expressions, statements};
use std::rc::Rc;

impl Search<'_, '_> {
    pub(super) fn parameter(&self, position: usize, environment: &Rc<Environment>) -> Origins {
        let function = &environment.function;
        if function.parameters[position].variadic {
            return Origins::open();
        }
        if function.shape != Shape::Method {
            return self.element_for_a_callback(position, environment);
        }
        if let Some(given) = self.given_input(position, environment) {
            return given;
        }
        self.once(format!("parameter {position} of {:p}", Rc::as_ptr(function)), || {
            let methods = self.reachable_methods();
            let calls = methods.iter().map(|caller| self.passed_in(&caller.function.body, caller, function, position));
            calls.fold(Origins::default(), Origins::join).or_open()
        })
    }

    fn passed_in(&self, body: &[Statement], caller: &Rc<Environment>, function: &Rc<Function>, position: usize) -> Origins {
        let calls = statements(body).into_iter().flat_map(expressions);

        calls.map(|call| self.passed_by(call, caller, function, position)).fold(Origins::default(), Origins::join)
    }

    fn passed_by(&self, call: &Expr, caller: &Rc<Environment>, function: &Rc<Function>, position: usize) -> Origins {
        let (class, name, arguments) = match &call.node {
            Node::Closure(closure) => return self.passed_in(&closure.body, &caller.child(closure), function, position),
            Node::MethodReference { name, .. } if name.eq_ignore_ascii_case(&function.name) => return Origins::open(),
            Node::Method { owner, name, arguments } if name.eq_ignore_ascii_case(&function.name) => (self.class_of(owner, caller), name.as_str(), arguments),
            Node::StaticMethod { class, name, arguments } if name.eq_ignore_ascii_case(&function.name) => {
                (self.types.static_class(class, caller).ok(), name.as_str(), arguments)
            }
            Node::New { class, arguments } if function.name == CONSTRUCTOR => (self.types.static_class(class, caller).ok(), CONSTRUCTOR, arguments),
            _ => return Origins::default(),
        };
        let Some(class) = class else { return Origins::open() };
        let is_called = self.types.project.method(&class, name).ok().flatten().is_some_and(|method| Rc::ptr_eq(&method, function));

        if is_called { self.argument(arguments, position, caller, function) } else { Origins::default() }
    }

    fn argument(&self, arguments: &[Argument], position: usize, caller: &Rc<Environment>, function: &Function) -> Origins {
        let parameter = &function.parameters[position];
        if arguments.iter().any(|argument| matches!(argument.value.node, Node::Unpack(_))) {
            return Origins::open();
        }

        match argument(arguments, position, &parameter.name).or(parameter.default.as_ref()) {
            Some(value) => self.of(value, caller),
            None => Origins::open(),
        }
    }
}
