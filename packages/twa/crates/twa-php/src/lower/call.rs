use super::Builder;
use super::assignment::has_reference;
use super::check::{Root, plain, root};
use super::form::{Form, form};
use super::place::has_null_safe;
use crate::language::Mode;
use crate::late::{Callee, ClassReference, Instruction, Late, Passed};
use mago_syntax::cst::{
    Access, Argument, ArgumentList, ClassLikeMemberSelector, Expression, FunctionCall, Literal, NamedArgument, PartialApplication, PartialArgument,
    PartialArgumentList, PositionalArgument, StaticMethodCall, Variable,
};
use twa_ir::graph::{Argument as Given, Line, Name, Operand, Reach};

impl Builder<'_, '_> {
    fn function_callee(&mut self, function: &Expression) -> Callee {
        match form(function) {
            Form::Name(identifier) => Callee::Function(std::iter::once(self.unit.resolved(identifier)).chain(self.unit.fallback(identifier)).collect()),
            _ => Callee::Value(self.link(function, Mode::Value)),
        }
    }

    pub fn function_call(&mut self, call: &FunctionCall) -> Operand {
        let line = self.unit.line(call);
        let callee = self.function_callee(call.function);
        let call_line = if matches!(callee, Callee::Function(_)) { line } else { self.unit.line(&call.argument_list) };

        self.finish_call(callee, Some(&call.argument_list), line, call_line)
    }

    pub fn method_call(&mut self, owner: Operand, method: &ClassLikeMemberSelector, arguments: &ArgumentList, line: Line) -> Operand {
        let name = self.member(method, true);

        self.finish_call(Callee::Method { receiver: owner, name }, Some(arguments), line, self.unit.line(method))
    }

    fn parent_hook(&self, class: &Expression, method: &ClassLikeMemberSelector, is_closure: bool, line: Line) -> Option<Callee> {
        let (Expression::Access(Access::StaticProperty(access)), ClassLikeMemberSelector::Identifier(method)) = (class, method) else { return None };
        if !matches!(form(access.class), Form::Parent) {
            return None;
        }
        let property = match &access.property {
            Variable::Direct(direct) => super::name(direct.name.strip_prefix(b"$").unwrap_or(direct.name)),
            Variable::Indirect(indirect) => match plain(indirect.expression) {
                Expression::Literal(literal @ (Literal::String(_) | Literal::Integer(_))) => literal_name(literal)?,
                _ => return None,
            },
            Variable::Nested(_) => return None,
        };
        let kind = super::name(method.value);
        let is_set = kind.eq_ignore_ascii_case("set");
        if !is_set && !kind.eq_ignore_ascii_case("get") {
            return None;
        }
        let title = format!("parent::${property}::{kind}()");
        let active = self.context.property.as_ref();
        let active_kind = self.context.function.as_ref().and_then(|function| function.rsplit("::").next());
        if self.context.class.is_none() {
            self.unit.fatal(line, "Cannot use \"parent\" when no class scope is active");
        } else if is_closure {
            self.unit.fatal(line, "Cannot create Closure for parent property hook call");
        } else if active.is_none() {
            self.unit.fatal(line, format!("Must not use {title} outside a property hook"));
        } else if let Some(active) = active.filter(|active| **active != property) {
            self.unit.fatal(line, format!("Must not use {title} in a different property (${active})"));
        } else if let Some(active) = active_kind.filter(|active| !active.eq_ignore_ascii_case(&kind)) {
            self.unit.fatal(line, format!("Must not use {title} in a different property hook ({active})"));
        }

        Some(Callee::ParentHook { property, is_set })
    }

    pub fn static_call(&mut self, call: &StaticMethodCall) -> Operand {
        let (line, call_line) = (self.unit.line(call), self.unit.line(&call.method));
        if let Some(callee) = self.parent_hook(call.class, &call.method, false, line) {
            return self.finish_call(callee, Some(&call.argument_list), line, call_line);
        }
        let class = self.class_reference(call.class);
        if self.has_object && matches!(class, ClassReference::Relative(_)) {
            self.slot("this".into());
        }
        let name = self.member(&call.method, true);

        self.finish_call(Callee::ClassMethod { class, name }, Some(&call.argument_list), line, call_line)
    }

    pub fn new_object(&mut self, class: ClassReference, arguments: Option<&ArgumentList>, line: Line) -> Operand {
        self.finish_call(Callee::New(class), arguments, line, line)
    }

    fn finish_call(&mut self, callee: Callee, arguments: Option<&ArgumentList>, line: Line, call_line: Line) -> Operand {
        let target = self.emit(Late::Prepare(callee), line);
        let mut passed = vec![];
        for (position, argument) in arguments.into_iter().flat_map(|list| list.arguments.iter()).enumerate() {
            passed.push(match argument {
                Argument::Positional(argument) => self.positional(&target, position, argument),
                Argument::Named(argument) => self.named(&target, position, argument),
            });
        }

        self.emit(Instruction::Call(target, passed), call_line)
    }

    fn positional(&mut self, target: &Operand, position: usize, argument: &PositionalArgument) -> Given {
        if argument.ellipsis.is_none() {
            return Given::Value(self.pass(target, position, None, argument.value));
        }
        let line = self.unit.line(argument);
        let passed = Passed::Spread(self.expression(argument.value));

        Given::Spread(self.emit(Late::Pass { target: target.clone(), position, name: None, passed }, line))
    }

    fn named(&mut self, target: &Operand, position: usize, argument: &NamedArgument) -> Given {
        let name = super::name(argument.name.value);

        Given::Named(name.clone(), self.pass(target, position, Some(name), argument.value))
    }

    fn pass(&mut self, target: &Operand, position: usize, name: Option<Name>, value: &Expression) -> Operand {
        let line = self.unit.line(value);
        let passed = if self.is_place(value) {
            match root(value) {
                Root::Place => Passed::Place(self.place(value)),
                Root::Built | Root::Temporary => Passed::Temporary(self.expression(value)),
            }
        } else if let Some((left, right)) = reference_assignment(value) {
            Passed::Result(self.assign_reference(left, right, line))
        } else if matches!(form(value), Form::Call) || is_reference_list(value) {
            Passed::Result(self.expression(value))
        } else {
            Passed::Value(self.expression(value))
        };

        self.emit(Late::Pass { target: target.clone(), position, name, passed }, line)
    }

    pub fn partial_application(&mut self, application: &PartialApplication) -> Operand {
        let line = self.unit.line(application);
        let (callee, arguments) = match application {
            PartialApplication::Function(application) => (self.function_callee(application.function), &application.argument_list),
            PartialApplication::Method(application) => {
                if has_null_safe(application.object) {
                    self.unit.fatal(line, "Cannot combine nullsafe operator with Closure creation");
                }
                let owner = self.link(application.object, Mode::Value);
                let name = self.selector(&application.method);

                (Callee::Method { receiver: owner, name }, &application.argument_list)
            }
            PartialApplication::StaticMethod(application) => {
                self.parent_hook(application.class, &application.method, true, line);
                let class = self.class_reference(application.class);
                let name = self.selector(&application.method);

                (Callee::ClassMethod { class, name }, &application.argument_list)
            }
        };
        if !matches!(arguments.arguments.as_slice(), [PartialArgument::VariadicPlaceholder(_)]) {
            return self.unknown("PartialArgument", "a call with a placeholder for one argument", Reach::Frame, line);
        }
        let call = self.emit(Late::Prepare(callee), line);

        self.emit(Late::Callable(call), line)
    }

    pub fn new_anonymous(&mut self, class: ClassReference, list: Option<&PartialArgumentList>, line: Line) -> Operand {
        let target = self.emit(Late::Prepare(Callee::New(class)), line);
        let mut passed = vec![];
        for (position, argument) in list.into_iter().flat_map(|list| list.arguments.iter()).enumerate() {
            passed.push(match argument {
                PartialArgument::Positional(argument) => self.positional(&target, position, argument),
                PartialArgument::Named(argument) => self.named(&target, position, argument),
                PartialArgument::NamedPlaceholder(_) | PartialArgument::Placeholder(_) | PartialArgument::VariadicPlaceholder(_) => {
                    self.unit.fatal(line, "Cannot create Closure for new expression");
                    continue;
                }
            });
        }

        self.emit(Instruction::Call(target, passed), line)
    }
}

fn literal_name(literal: &Literal) -> Option<Name> {
    match literal {
        Literal::String(text) => text.value.map(super::name),
        Literal::Integer(integer) => integer.value.map(|value| value.to_string().into()),
        Literal::Float(_) | Literal::True(_) | Literal::False(_) | Literal::Null(_) => None,
    }
}

fn reference_assignment<'a>(value: &'a Expression<'a>) -> Option<(&'a Expression<'a>, &'a Expression<'a>)> {
    let Expression::Assignment(assignment) = plain(value) else { return None };
    let Form::Reference(right) = form(assignment.rhs) else { return None };

    Some((assignment.lhs, right))
}

fn is_reference_list(value: &Expression) -> bool {
    matches!(plain(value), Expression::Assignment(assignment) if has_reference(assignment.lhs))
}
