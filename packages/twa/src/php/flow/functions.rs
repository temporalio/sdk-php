use super::names::Target;
use super::sites::Sites;
use super::{NO_PLACE, Reader};
use crate::flow::{Action, Captured, Name, Parameter, Step, Tree, Value, Write};
use crate::php::body::Body;
use crate::php::site::Site;
use mago_span::HasSpan;
use mago_syntax::cst::{
    Closure, Expression, FunctionLikeParameterList, MethodBody, Node, PropertyHook,
    PropertyHookBody, PropertyHookConcreteBody,
};

const SETTER: &[u8] = b"set";

impl<'c, 'arena> Body<'c, 'arena> {
    pub(in crate::php) fn tree(
        &self,
        node: Node<'arena, 'arena>,
        before: &[Site],
        sites: &[Site],
    ) -> Tree {
        let sites = Sites::of(self.scope().function, before, sites);
        let mut reader = Reader::new(self, sites);
        let (parameters, captured) = reader.function(node);
        if !matches!(node, Node::Program(_)) {
            reader.tell_missing_calls();
        }
        Tree {
            parameters,
            captured,
            steps: reader.steps,
        }
    }
}

impl<'arena> Reader<'_, '_, 'arena> {
    fn function(&mut self, node: Node<'arena, 'arena>) -> (Vec<Parameter>, Vec<Captured>) {
        match node {
            Node::Program(program) => self.statements(&program.statements),
            Node::Function(function) => {
                let parameters = self.parameters(&function.parameter_list);
                self.statements(&function.body.statements);
                return (parameters, vec![]);
            }
            Node::Method(method) => {
                let parameters = self.parameters(&method.parameter_list);
                if let MethodBody::Concrete(body) = &method.body {
                    self.statements(&body.statements);
                }
                return (parameters, vec![]);
            }
            Node::Closure(closure) => {
                let parameters = self.parameters(&closure.parameter_list);
                self.statements(&closure.body.statements);
                return (parameters, captured(closure));
            }
            Node::ArrowFunction(closure) => {
                let parameters = self.parameters(&closure.parameter_list);
                let captured = self.captured_by_arrow(closure);
                self.give_back(closure.expression);
                return (parameters, captured);
            }
            Node::PropertyHook(hook) => return (self.hook(hook), vec![]),
            Node::FunctionLikeParameterDefaultValue(default) => self.give_back(default.value),
            _ => {}
        }
        (vec![], vec![])
    }

    fn parameters(&mut self, list: &'arena FunctionLikeParameterList<'arena>) -> Vec<Parameter> {
        for parameter in list.parameters.iter() {
            if parameter.is_promoted_property() {
                let name = without_a_dollar(parameter.variable.name);
                let write = Write {
                    name: Name::Field(name.clone()),
                    value: Value::Name(Name::Local(name)),
                    adds: false,
                };
                self.step(parameter, Action::Write(write));
            }
        }
        let parameters = list.parameters.iter().map(|parameter| Parameter {
            name: without_a_dollar(parameter.variable.name),
            is_shared: parameter.is_reference(),
            takes_the_rest: parameter.is_variadic(),
        });
        parameters.collect()
    }

    fn hook(&mut self, hook: &'arena PropertyHook<'arena>) -> Vec<Parameter> {
        let parameters = hook.parameter_list.as_ref();
        let parameters = parameters.map_or(vec![], |list| self.parameters(list));
        if let PropertyHookBody::Concrete(body) = &hook.body {
            match body {
                PropertyHookConcreteBody::Block(block) => self.statements(&block.statements),
                PropertyHookConcreteBody::Expression(body) if hook.name.value == SETTER => {
                    let value = self.value(body.expression);
                    let name = self.property_of_hook();
                    let line = self.body.line(hook.span());
                    self.write(Target::of(name, line), value);
                }
                PropertyHookConcreteBody::Expression(body) => self.give_back(body.expression),
            }
        }
        parameters
    }

    fn property_of_hook(&self) -> Name {
        let functions = self.body.classes.functions;
        let name = &functions.row(self.body.scope().function).name;
        let property = name.rsplit("::").nth(1).unwrap_or_default();
        Name::Field(without_a_dollar(property.as_bytes()))
    }

    pub(super) fn give_back(&mut self, expression: &'arena Expression<'arena>) {
        let reads = self.reads([expression]);
        let value = self.value(expression);
        self.step(expression, Action::Return { value, reads });
    }

    fn tell_missing_calls(&mut self) {
        for number in self.sites.left() {
            let line = self.sites.site(number).line;
            let action = Action::NotKnown(NO_PLACE);
            self.steps.push(Step { line, action });
        }
    }
}

fn captured(closure: &Closure) -> Vec<Captured> {
    let clauses = closure.use_clause.iter();
    let captured = clauses.flat_map(|clause| clause.variables.iter());
    let captured = captured.map(|captured| Captured {
        name: without_a_dollar(captured.variable.name),
        is_shared: captured.ampersand.is_some(),
    });
    captured.collect()
}

pub fn without_a_dollar(name: &[u8]) -> String {
    let name = name.strip_prefix(b"$").unwrap_or(name);
    String::from_utf8_lossy(name).into_owned()
}
