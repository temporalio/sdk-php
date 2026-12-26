use super::Reader;
use super::arguments::{passed, passed_in_part};
use crate::flow::Value;
use crate::graph::FunctionId;
use crate::php::callees::{Callee, Callees};
use mago_span::HasSpan;
use mago_syntax::cst::{
    AnonymousClass, Call, ClassLikeMemberSelector, Expression, Instantiation, PartialApplication,
    Pipe,
};

impl<'arena> Reader<'_, '_, 'arena> {
    pub(super) fn call(&mut self, call: &'arena Call<'arena>) -> Value {
        let mut arguments = passed(call.get_argument_list());
        let (at, object) = match call {
            Call::Function(call) => (call.function.span(), Some(call.function)),
            Call::Method(call) => (call.method.span(), Some(call.object)),
            Call::NullSafeMethod(call) => (call.method.span(), Some(call.object)),
            Call::StaticMethod(call) => (call.method.span(), None),
        };
        let site = self.sites.take_first(at);
        let object = match call {
            Call::Function(call) if is_a_name(call.function) => None,
            _ => object.map(|object| self.object(object)),
        };
        match call {
            Call::Function(_) => {}
            Call::Method(call) => self.selector(&call.method),
            Call::NullSafeMethod(call) => {
                self.go_on_with(call.object);
                self.selector(&call.method);
            }
            Call::StaticMethod(call) => {
                self.class(call.class);
                self.selector(&call.method);
            }
        }
        if let Some(site) = site
            && self
                .body
                .gives_an_object_first(call, &self.sites.site(site).target)
        {
            let object = arguments.remove(0);
            self.value(object.value);
        }
        self.call_at(at, site, object, arguments)
    }

    pub(super) fn create(&mut self, new: &'arena Instantiation<'arena>) -> Value {
        let at = new.new.span();
        let site = self.sites.take_first(at);
        self.class(new.class);
        let arguments = new.argument_list.as_ref().map_or(vec![], passed);
        self.call_at(at, site, None, arguments)
    }

    pub(super) fn create_anonymous(&mut self, class: &'arena AnonymousClass<'arena>) -> Value {
        let at = class.new.span();
        let site = self.sites.take_first(at);
        let arguments = class.argument_list.as_ref().map_or(vec![], passed_in_part);
        self.call_at(at, site, None, arguments)
    }

    pub(super) fn pipe(&mut self, pipe: &'arena Pipe<'arena>) -> Value {
        let site = self.sites.take_first(pipe.callable.span());
        let input = super::arguments::Passed {
            name: None,
            value: pipe.input,
            is_unpacked: false,
        };
        let called = self.branch(|reader| reader.value(pipe.callable));
        self.call_at(pipe.callable.span(), site, Some(called.1), vec![input])
    }

    pub(super) fn partial(&mut self, partial: &'arena PartialApplication<'arena>) -> Value {
        match partial {
            PartialApplication::Function(partial) => {
                if !is_a_name(partial.function) {
                    self.object(partial.function);
                }
            }
            PartialApplication::Method(partial) => {
                self.object(partial.object);
                self.selector(&partial.method);
            }
            PartialApplication::StaticMethod(partial) => {
                self.class(partial.class);
                self.selector(&partial.method);
            }
        }
        for passed in passed_in_part(partial.get_argument_list()) {
            self.value(passed.value);
        }
        function(&self.body.partial(partial))
    }

    pub(super) fn selector(&mut self, selector: &'arena ClassLikeMemberSelector<'arena>) {
        match selector {
            ClassLikeMemberSelector::Variable(variable) => {
                self.variable(variable);
            }
            ClassLikeMemberSelector::Expression(selector) => {
                self.value(selector.expression);
            }
            ClassLikeMemberSelector::Identifier(_) | ClassLikeMemberSelector::Missing(_) => {}
        }
    }

    pub(super) fn class(&mut self, class: &'arena Expression<'arena>) {
        if !is_a_name(class) {
            self.object(class);
        }
    }
}

pub fn is_a_name(expression: &Expression) -> bool {
    matches!(
        expression,
        Expression::Identifier(_)
            | Expression::Self_(_)
            | Expression::Static(_)
            | Expression::Parent(_)
    )
}

fn function(callees: &Callees) -> Value {
    let functions = functions_of(callees);
    if functions.is_empty() || !callees.is_known() {
        Value::NotKnown
    } else {
        Value::Function(functions)
    }
}

fn functions_of(callees: &Callees) -> Vec<FunctionId> {
    let functions = callees.functions.iter().flat_map(|callee| match callee {
        Callee::OfCaller(of_caller) => functions_of(&of_caller.for_any_class),
        callee => callee.function().into_iter().collect(),
    });
    functions.collect()
}
