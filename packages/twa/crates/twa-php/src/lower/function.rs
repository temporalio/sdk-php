use super::check::Target;
use super::form::{Form, form};
use super::{Builder, Context, name};
use crate::declaration::{Attribute, Declaration, Flags, Parameter, Shape, Signature, Type};
use crate::language::Mode;
use crate::late::{Instruction, Place};
use mago_syntax::cst::{
    ArrowFunction, AttributeList, Closure, Expression, Function, FunctionLikeParameter, FunctionLikeParameterList, Literal, PartialArgument,
};
use twa_ir::graph::{self, Creation, End, FunctionId, Line, Link, Name, Operand, Passing};

pub struct Head<'e, 'a> {
    pub name: Name,
    pub shape: Shape,
    pub flags: Flags,
    pub line: Line,
    pub end_line: Line,
    pub returns_reference: bool,
    pub parameters: Option<&'e FunctionLikeParameterList<'a>>,
    pub result: Option<Type>,
    pub attributes: &'e [AttributeList<'a>],
    pub implicit: Option<Parameter>,
}

type Captures = [(Name, bool)];

impl<'u, 'a> Builder<'u, 'a> {
    pub fn function(&mut self, function: &Function) {
        let line = self.unit.line(function);
        let name = self.unit.declared(&function.name);
        let context = Context { function: Some(name.clone()), ..Context::default() };
        let outer = std::mem::replace(&mut self.context, context.clone());
        let head = Head {
            name: name.clone(),
            shape: Shape::Function,
            flags: Flags::default(),
            line,
            end_line: self.unit.end_line(function),
            returns_reference: function.ampersand.is_some(),
            parameters: Some(&function.parameter_list),
            result: function.return_type_hint.as_ref().map(|result| self.hint(&result.hint)),
            attributes: function.attribute_lists.as_slice(),
            implicit: None,
        };
        let function = self.routine(head, context, |builder| builder.statements(function.body.statements.as_slice()));
        self.context = outer;
        self.check_attributes(&self.unit.function(function).signature.attributes, Target::Function);
        self.declare(Declaration::Function(function), None, line);
    }

    pub fn routine(&self, head: Head, context: Context, body: impl FnOnce(&mut Builder<'u, 'a>)) -> FunctionId {
        self.build(head, context, &[], body).0
    }

    fn build(&self, head: Head, context: Context, captures: &Captures, body: impl FnOnce(&mut Builder<'u, 'a>)) -> (FunctionId, Vec<Name>) {
        let mut builder = Builder::new(self.unit, context, head.shape, head.returns_reference);
        let is_inner = matches!(head.shape, Shape::Arrow | Shape::Closure);
        builder.has_object = !head.flags.is_static && if is_inner { self.has_object } else { builder.context.class.is_some() };
        builder.has_result = head.result.as_ref().is_some_and(|result| *result != Type::Void);
        let list = head.parameters.map_or(&[][..], |list| list.parameters.as_slice());
        let (mut parameters, mut details): (Vec<_>, Vec<_>) =
            list.iter().enumerate().map(|(position, parameter)| builder.parameter(parameter, &list[position + 1..], &head)).unzip();
        if let Some(detail) = head.implicit {
            let slot = builder.slot(detail.name.clone());
            parameters.push(graph::Parameter { slot, passing: Passing::Value, is_variadic: false, default: None });
            details.push(detail);
        }
        if head.returns_reference && head.result == Some(Type::Void) {
            let title = builder.title(&head.name);
            self.unit.notice(head.line, "Deprecated", format!("{title}(): Returning by reference from a void function is deprecated"));
        }
        let names: Vec<_> = captures.iter().map(|(name, _)| name.clone()).collect();
        let mut captures: Vec<_> = captures.iter().map(|(name, is_shared)| builder.capture(name.clone(), *is_shared)).collect();
        builder.statics.extend(names);
        for parameter in details.iter().filter(|parameter| parameter.promoted.is_some()) {
            builder.promote(parameter, head.line);
        }
        let own = builder.slots.clone();
        body(&mut builder);
        builder.check_generator(head.result.as_ref(), head.line);
        let mut free: Vec<_> = builder.slots.iter().filter(|name| !own.contains(*name) && ***name != *"this").cloned().collect();
        if head.shape != Shape::Arrow {
            free.clear();
        }
        if matches!(head.shape, Shape::Arrow | Shape::Closure) && !head.flags.is_static && builder.slots.contains("this") {
            free.push("this".into());
        }
        captures.extend(free.iter().map(|name| builder.capture(name.clone(), false)));
        let signature = Signature {
            flags: head.flags,
            result: head.result,
            attributes: self.attributes(head.attributes),
            parameters: details,
            ..builder.signature(head.shape, head.line, head.end_line)
        };

        (builder.finish(head.name, signature, captures, parameters), free)
    }

    fn capture(&mut self, name: Name, is_shared: bool) -> graph::Parameter {
        let passing = if is_shared { Passing::Cell } else { Passing::Value };

        graph::Parameter { slot: self.slot(name), passing, is_variadic: false, default: None }
    }

    fn promote(&mut self, parameter: &Parameter, line: Line) {
        let property = Place::slot(self.slot("this".into())).with(Link::Field(Operand::text(parameter.name.as_bytes())));
        let slot = self.slot(parameter.name.clone());
        if parameter.by_reference {
            let cell = self.emit(Instruction::Refer(Place::slot(slot)), line);
            self.emit(Instruction::Bind(property, cell), line);
        } else {
            self.store(property, Operand::Slot(slot), line);
        }
    }

    fn title(&self, name: &Name) -> String {
        match (&self.context.class, self.context.is_closure) {
            (Some(class), false) => format!("{class}::{name}"),
            _ => name.to_string(),
        }
    }

    fn parameter(&mut self, parameter: &FunctionLikeParameter, later: &[FunctionLikeParameter], head: &Head) -> (graph::Parameter, Parameter) {
        let line = self.unit.line(parameter);
        let bare = name(parameter.variable.name.strip_prefix(b"$").unwrap_or(parameter.variable.name));
        let title = self.title(&head.name);
        let mut hint = parameter.hint.as_ref().map(|hint| self.hint(hint));
        let default = parameter.default_value.as_ref().map(|default| default.value);
        let makes_nullable = parameter.modifiers.is_empty()
            && parameter.hooks.is_none()
            && default.is_some_and(is_null)
            && hint.as_ref().is_some_and(|hint| !accepts_null(hint));
        let required = later.iter().rev().find(|later| later.default_value.is_none() && later.ellipsis.is_none());
        if let Some(required) = required.filter(|_| default.is_some() && !makes_nullable) {
            let required = name(required.variable.name);
            let message =
                format!("{title}(): Optional parameter ${bare} declared before required parameter {required} is implicitly treated as a required parameter");
            self.unit.notice(line, "Deprecated", message);
        }
        if makes_nullable {
            let message = format!("{title}(): Implicitly marking parameter ${bare} as nullable is deprecated, the explicit nullable type must be used instead");
            self.unit.notice(line, "Deprecated", message);
            hint = hint.map(nullable);
        }
        let given = default.map(|value| self.value_routine(value));
        self.check_parameter_default(&bare, given, hint.as_ref(), line);
        let is_promoted = !parameter.modifiers.is_empty() || parameter.hooks.is_some();
        let hooks = parameter.hooks.as_ref().map(|hooks| self.hooks(&bare, hint.as_ref(), hooks.hooks.as_slice()));
        let is_virtual = hooks.as_ref().is_some_and(|(_, uses_backing)| !uses_backing);

        let default = given.filter(|_| required.is_none());
        let by_reference = parameter.ampersand.is_some();
        let passed = graph::Parameter {
            slot: self.slot(bare.clone()),
            passing: if by_reference { Passing::Cell } else { Passing::Value },
            is_variadic: parameter.ellipsis.is_some(),
            default,
        };
        let detail = Parameter {
            hooks: hooks.unwrap_or_default().0,
            is_virtual,
            is_optional: default.is_some(),
            variadic: passed.is_variadic,
            by_reference,
            promoted: is_promoted.then(|| self.flags(parameter.modifiers.as_slice())),
            attributes: self.attributes(parameter.attribute_lists.as_slice()),
            name: bare,
            hint,
        };

        self.check_attributes(&detail.attributes, if is_promoted { Target::PromotedProperty } else { Target::Parameter });

        (passed, detail)
    }

    fn attribute(&self, attribute: &mago_syntax::cst::Attribute) -> Attribute {
        let given = attribute.argument_list.iter().flat_map(|list| list.arguments.iter()).filter_map(|argument| match argument {
            PartialArgument::Positional(argument) => Some((None, self.value_routine(argument.value))),
            PartialArgument::Named(argument) => Some((Some(name(argument.name.value)), self.value_routine(argument.value))),
            PartialArgument::NamedPlaceholder(_) | PartialArgument::Placeholder(_) | PartialArgument::VariadicPlaceholder(_) => {
                self.unit.unknown(self.unit.line(attribute), "PHP does not accept a placeholder as an attribute argument");

                None
            }
        });

        Attribute { name: self.unit.resolved(&attribute.name), line: self.unit.line(attribute), arguments: given.collect() }
    }

    pub fn attributes(&self, lists: &[AttributeList]) -> Vec<Attribute> {
        let attributes = lists.iter().flat_map(|list| list.attributes.iter());

        attributes.map(|attribute| self.attribute(attribute)).collect()
    }

    fn closure_name(&self, line: Line) -> Name {
        match (&self.context.function, &self.context.class) {
            (Some(function), _) if self.context.is_closure => format!("{{closure:{function}:{line}}}").into(),
            (Some(function), Some(class)) => format!("{{closure:{class}::{function}():{line}}}").into(),
            (Some(function), None) => format!("{{closure:{function}():{line}}}").into(),
            (None, _) => format!("{{closure:{}:{line}}}", self.unit.path).into(),
        }
    }

    pub fn closure(&mut self, closure: &Closure) -> Operand {
        let line = self.unit.line(closure);
        let name = self.closure_name(line);
        let mut captures = vec![];
        for item in closure.use_clause.iter().flat_map(|clause| clause.variables.iter()) {
            let captured = super::name(item.variable.name.strip_prefix(b"$").unwrap_or(item.variable.name));
            if &*captured == "this" {
                self.unit.fatal(line, "Cannot use $this as lexical variable");
            }
            if captures.iter().any(|(known, _)| *known == captured) {
                self.unit.fatal(line, format!("Cannot use variable ${captured} twice"));
            }
            if is_auto_global(&captured) {
                self.unit.fatal(line, "Cannot use auto-global as lexical variable");
            }
            let is_parameter = |parameter: &FunctionLikeParameter| parameter.variable.name.strip_prefix(b"$") == Some(captured.as_bytes());
            if closure.parameter_list.parameters.iter().any(is_parameter) {
                self.unit.fatal(line, format!("Cannot use lexical variable ${captured} as a parameter name"));
            }
            captures.push((captured, item.ampersand.is_some()));
        }
        let head = Head {
            name: name.clone(),
            shape: Shape::Closure,
            flags: Flags { is_static: closure.r#static.is_some(), ..Flags::default() },
            line,
            end_line: self.unit.end_line(closure),
            returns_reference: closure.ampersand.is_some(),
            parameters: Some(&closure.parameter_list),
            result: closure.return_type_hint.as_ref().map(|result| self.hint(&result.hint)),
            attributes: closure.attribute_lists.as_slice(),
            implicit: None,
        };
        let context = Context { function: Some(name), is_closure: true, property: None, ..self.context.clone() };
        let (function, free) = self.build(head, context, &captures, |builder| builder.statements(closure.body.statements.as_slice()));
        let captures = captures.into_iter().map(|(name, is_shared)| {
            let slot = self.slot(name);

            if is_shared { self.emit(Instruction::Refer(Place::slot(slot)), line) } else { Operand::Slot(slot) }
        });
        let mut captures: Vec<_> = captures.collect();
        captures.extend(self.free_values(free, line));

        self.emit(Instruction::New(Creation::Closure { function, captures }), line)
    }

    pub fn arrow_function(&mut self, function: &ArrowFunction) -> Operand {
        let line = self.unit.line(function);
        let name = self.closure_name(line);
        let head = Head {
            name: name.clone(),
            shape: Shape::Arrow,
            flags: Flags { is_static: function.r#static.is_some(), ..Flags::default() },
            line,
            end_line: self.unit.end_line(function),
            returns_reference: function.ampersand.is_some(),
            parameters: Some(&function.parameter_list),
            result: function.return_type_hint.as_ref().map(|result| self.hint(&result.hint)),
            attributes: function.attribute_lists.as_slice(),
            implicit: None,
        };
        let context = Context { function: Some(name), is_closure: true, property: None, ..self.context.clone() };
        let (function, free) = self.build(head, context, &[], |builder| builder.return_value(function.expression));
        let captures = self.free_values(free, line);

        self.emit(Instruction::New(Creation::Closure { function, captures }), line)
    }

    fn free_values(&mut self, names: Vec<Name>, line: Line) -> Vec<Operand> {
        let values = names.into_iter().map(|name| {
            let slot = self.slot(name);

            self.load(Place::slot(slot), Mode::Raw, line)
        });

        values.collect()
    }

    pub fn return_value(&mut self, value: &Expression) {
        let line = self.unit.line(value);
        let value = self.returned(value, line);
        let value = self.checked(value, line);
        self.end(End::Return(value), line);
    }
}

pub fn is_auto_global(name: &str) -> bool {
    ["GLOBALS", "_GET", "_POST", "_COOKIE", "_SERVER", "_ENV", "_REQUEST", "_FILES", "_SESSION"].contains(&name)
}

fn is_null(value: &Expression) -> bool {
    let Form::Name(name) = form(value) else {
        return matches!(value, Expression::Literal(Literal::Null(_)));
    };

    name.last_segment().eq_ignore_ascii_case(b"null")
}

fn accepts_null(hint: &Type) -> bool {
    match hint {
        Type::Null | Type::Mixed | Type::Nullable(_) => true,
        Type::Union(members) => members.contains(&Type::Null),
        _ => false,
    }
}

fn nullable(hint: Type) -> Type {
    match hint {
        Type::Union(mut members) => {
            members.push(Type::Null);

            Type::Union(members)
        }
        Type::Intersection(_) => Type::Union(vec![hint, Type::Null]),
        hint => Type::Nullable(Box::new(hint)),
    }
}
