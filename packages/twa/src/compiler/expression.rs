use super::comparison::is_constant;
use super::operators::{outside_the_range, range_message};
use super::order::is_write;
use super::{Compiler, NULL, OPAQUE, PHP_ERROR, unsupported};
use crate::api::failures::{self};
use crate::api::{self};
use crate::ast::{Cast, Expr, Function, Node, Operator};
use crate::callable_value::facade_entry;
use crate::callable_value::facade_method;
use crate::compiler::WORKFLOW_OBJECT;
use crate::error::{Error, Nesting, Result};
use crate::project::short_name;
use crate::routine::Frame;
use crate::types::{Kind, Type, holds_generator};
use crate::uses::is_read_once;
use crate::{process_exit, tla};
use std::rc::Rc;

const TWO_GENERATOR_USES: &str = "generator that the workflow can use more than one time";
const SAGA: &str = "Temporal\\Workflow\\Saga";

impl<'a> Compiler<'a> {
    pub(crate) fn expression(&mut self, expression: &Expr, frame: &Rc<Frame>) -> Result<String> {
        let value = self.translated(expression, frame)?;
        if value.contains(OPAQUE) {
            self.record_library_call(expression, frame)?;
        }

        Ok(value)
    }

    fn translated(&mut self, expression: &Expr, frame: &Rc<Frame>) -> Result<String> {
        let at = &expression.at;
        let Some(_nesting) = Nesting::enter() else { return Err(Error::nested(at)) };
        if let Some(options) = self.made_options(expression, frame)? {
            return Ok(options);
        }
        let kind = self.expression_type(expression, &frame.environment)?;
        if kind.kind == Kind::Child && kind.options.is_built && matches!(expression.node, Node::Method { .. } | Node::StaticMethod { .. }) {
            return self.foreign_child(expression, &kind, frame);
        }
        self.assume_whole_input(expression, &kind);
        if kind.is_static() && !matches!(expression.node, Node::Assign(..) | Node::Ternary { .. } | Node::Match { .. } | Node::Binary(Operator::Coalesce, ..)) {
            self.static_value(expression, frame)?;
            return Ok(kind.class.as_ref().filter(|_| kind.kind == Kind::Activity).map_or(NULL.into(), |class| tla::string(class)));
        }

        match &expression.node {
            Node::Float(_) if self.sets_option => Ok(OPAQUE.into()),
            Node::Float(number) => {
                self.assume_unknown(&format!("the float {number}"), at);
                Ok(OPAQUE.into())
            }
            Node::ClassConstant { name, .. } if kind.is_opaque() => {
                self.assume_unknown(&format!("the value of the constant {name}"), at);
                Ok(OPAQUE.into())
            }
            Node::StaticVariable(name) => {
                self.assume_unknown(&format!("the value of the static variable ${name}"), at);
                Ok(OPAQUE.into())
            }
            Node::StaticProperty { class, name } if kind.is_opaque() => {
                let shared = self.types.shared_property(at, class, name, &frame.environment)?;
                let reason = shared.map(|(_, reason)| format!(" ({reason})")).unwrap_or_default();
                self.assume_unknown(&format!("the value of the static property ${name}{reason}"), at);
                Ok(OPAQUE.into())
            }
            Node::Clone(value) if kind.kind == Kind::Object => {
                self.writable(at)?;
                let value = self.expression(value, frame)?;
                let id = self.slot(frame, "object");
                self.call_into("clone", vec![("object", value)], &id, frame, at)?;
                if let Some(class) = kind.class.as_ref()
                    && let Some(hook) = self.project.method(class, "__clone")?
                {
                    self.inline_method(class, &hook, self.load(&id), &[], frame, at)?;
                }
                Ok(self.load(&id))
            }
            Node::Clone(value) => {
                self.assume_unknown("the value of the clone", at);
                self.opaque(&[value], frame)
            }
            Node::Null | Node::Bool(_) | Node::Int(_) | Node::String(_) | Node::ClassConstant { .. } => {
                self.constant(expression, frame.environment.constant_scope(expression))
            }
            Node::StaticProperty { class, name } => {
                let value = self.types.static_property(at, class, name, &frame.environment)?;
                if tla::outside_the_model(&value).is_some() {
                    return Err(outside_the_range(at));
                }
                Ok(tla::literal(&value))
            }
            Node::ClassOf(value) => self.opaque(&[value], frame),
            Node::Interpolated(parts) => self.interpolated(parts, frame),
            Node::Array(_) if kind.kind == Kind::Opaque => self.opaque(&expression.children(), frame),
            Node::Array(items) => self.array(items, frame, at),
            Node::Variable(name) if holds_generator(&kind) && !is_read_once(&frame.environment.function, name) => unsupported(at, TWO_GENERATOR_USES),
            Node::Variable(name) => self.read(name, frame, at),
            Node::Property { .. } if holds_generator(&kind) => unsupported(at, TWO_GENERATOR_USES),
            Node::Assign(target, value) => self.assignment(target, value, frame),
            Node::Compound(operator, target, value) => self.compound(*operator, target, value, &kind, frame),
            Node::Increment { target, .. } if self.changes_target(target, frame) => unsupported(at, "change in the target of an assignment"),
            Node::Increment { target, step, prefix } => {
                let counted = self.expression_type(target, &frame.environment)?;
                let is_static = matches!(target.node, Node::StaticVariable(_));
                if is_static {
                    self.assume_safe("the static value", "the value is a number", "the change of the static value", at);
                }
                let is_unknown_number = is_static || counted.kind == Kind::Opaque && matches!(counted.class.as_deref(), Some("int" | "float"));
                if counted.is_text_or_unknown() && !is_static {
                    self.assume_unknown("the value of the increment", at);
                    if counted.kind == Kind::Opaque {
                        self.assume_safe("the type of the value of the increment", "the increment raises no PHP error", "the increment", at);
                    }
                }
                let is_text = counted.is_text_or_unknown();
                if counted.nullable && is_unknown_number || counted.kind != Kind::Int && !is_unknown_number && !is_text {
                    return unsupported(at, "increment of a value that is not an int");
                }
                let old = self.expression(target, frame)?;
                if is_unknown_number || is_text {
                    self.assign(target, OPAQUE.into(), &kind, frame)?;
                    return Ok(old);
                }
                let number = if counted.nullable { format!("Number({old})") } else { old.clone() };
                let changed = format!("Plus({number}, {step}, {})", range_message(at));
                let keeps_null = counted.nullable && *step < 0;
                let value = if keeps_null { format!("(IF {old} = Null THEN Null ELSE {changed})") } else { changed };
                self.assign(target, value, &if keeps_null { Type::from(Kind::Int).or_null() } else { Kind::Int.into() }, frame)?;
                if *prefix { self.expression(target, frame) } else { Ok(old) }
            }
            Node::Property { owner, name, nullsafe } => self.property(owner, name, *nullsafe, &kind, false, frame),
            Node::Index { .. } if let Some(value) = api::info::read(self, expression, frame)? => Ok(value),
            Node::Index { array, key } => match key {
                Some(key) if !kind.is_opaque() => {
                    let values = self.operands(&[array, key], frame)?;
                    Ok(format!("Get({}, {})", values[0], self.key(key, &values[1], frame)?))
                }
                Some(key) => {
                    let unknown = self.opaque(&[array, key], frame)?;
                    Ok(self.known_element(array, key, frame).unwrap_or(unknown))
                }
                None => self.opaque(&[array], frame),
            },
            Node::Yield(value) => self.suspend(value.as_deref(), frame, at),
            Node::YieldFrom(value) => self.delegate(value, false, frame),
            Node::Binary(operator @ (Operator::And | Operator::Or), left, right) => self.logical(left, right, *operator == Operator::And, frame, at),
            Node::Binary(Operator::Coalesce, left, right) => self.coalesce(left, right, frame, at),
            Node::Binary(Operator::Xor, left, right) => {
                let values = self.operands(&[left, right], frame)?;
                if kind.is_opaque() {
                    return Ok(OPAQUE.into());
                }
                Ok(format!("({} /= {})", self.truth_of(left, values[0].clone(), frame)?, self.truth_of(right, values[1].clone(), frame)?))
            }
            Node::Binary(operator, ..) if let Some((value, class)) = self.types.class_test(expression, &frame.environment)? => {
                let test = self.is_exactly(value, &class, frame, at)?;
                Ok(if matches!(operator, Operator::NotEqual | Operator::NotIdentical) { format!("~{test}") } else { test })
            }
            Node::Binary(Operator::InstanceOf, value, class) if !kind.is_opaque() => match self.types.class_text(class, &frame.environment) {
                Ok(class) => self.instance_of(value, class.trim_start_matches('\\'), frame),
                Err(_) => self.instance_of_named(value, class, frame),
            },
            Node::Binary(operator, left, right) => {
                if let Ok(value) = self.project.evaluate(expression, frame.environment.constant_scope(expression)) {
                    if tla::outside_the_model(&value).is_some() {
                        return Err(outside_the_range(at));
                    }
                    if *operator == Operator::Divide {
                        return Ok(tla::literal(&value));
                    }
                }
                self.binary(*operator, left, right, &kind, frame, at)
            }
            Node::Negate(operand) => {
                self.assume_unknown_operation(Operator::Subtract, operand, operand, frame, at)?;
                let value = self.expression(operand, frame)?;
                self.assume_numbers("-", &[operand], frame, at)?;
                Ok(if kind.is_opaque() { OPAQUE.into() } else { format!("(-Number({value}))") })
            }
            Node::Not(value) => Ok(format!("~{}", self.truth(value, frame)?)),
            Node::Empty(value) => {
                let read = self.quiet(value, frame)?;
                Ok(format!("~{}", self.truth_of(value, read, frame)?))
            }
            Node::Cast(Cast::Bool, value) => self.truth(value, frame),
            Node::Cast(cast, value) => self.cast(*cast, value, frame),
            Node::Isset(values) => self.isset(values, frame),
            Node::InstanceOf(value, _) if kind.is_opaque() => {
                self.assume_unknown("the class of the value", at);
                self.opaque(&[value], frame)
            }
            Node::InstanceOf(value, class) => self.instance_of(value, class, frame),
            Node::Ternary { condition, then, otherwise }
                if self.sets_option && is_constant(then) && is_constant(otherwise) && self.has_unknown([&**condition], frame)? =>
            {
                self.expression(condition, frame)?;
                Ok(OPAQUE.into())
            }
            Node::Ternary { condition, then, otherwise } => self.ternary(condition, then, otherwise, frame, at),
            Node::Match { .. } if self.pure && expression.any(&mut |node| is_write(node)) => unsupported(at, "effect in a condition"),
            Node::Match { subject, arms, default } => {
                let whole = if self.pure { None } else { self.attempt(frame, &mut |compiler| compiler.expression(expression, frame)) };
                whole.map_or_else(|| self.choice(subject, arms, default.as_deref(), frame, at), Ok)
            }
            Node::Throw(error) => {
                if let Node::New { class, .. } = &error.node {
                    self.locate("CompleteWorkflow", short_name(class), at);
                    if self.project.is_a(class, "Error")? {
                        self.locate(PHP_ERROR, short_name(class), at);
                    }
                }
                if self.types.of(error, &frame.environment)?.is_opaque() {
                    let (origin, action) = self.types.unknown_origin(error, &frame.environment)?;
                    return Err(Error::refused(at, format!("Unsupported throw {origin}"), &action));
                }
                if let Type { kind: Kind::Object, class: Some(class), .. } = self.types.of(error, &frame.environment)? {
                    self.project.decided_is_a(&class, "Throwable")?;
                }
                let failure = self.expression(error, frame)?;
                failures::thrown(self, error, &failure, frame)?;
                if frame.environment.class == SAGA {
                    self.compensates = true;
                    self.add_field("uncompensated", tla::boolean(false));
                    let left = self.read("i", frame, at)?;
                    self.step(&format!("[{} EXCEPT !.uncompensated = @ \\/ {left} > 0]", self.state()), at)?;
                }
                self.throw(failure, frame, at)?;
                Ok(NULL.into())
            }
            Node::Closure(function) if self.types.referenced_method(function, &frame.environment)?.is_some() => {
                self.method_closure(&kind, WORKFLOW_OBJECT.into(), at)
            }
            Node::Closure(function) if let Some(name) = facade_method(function) => Ok(tla::record(&[("pc", facade_entry(&name))])),
            Node::Closure(function) => {
                self.writable(at)?;
                if function.is_static && mentions_this(function) {
                    return unsupported(at, "$this in a static closure");
                }
                self.closure(function, frame, at)
            }
            Node::New { class, arguments } => self.create(class, arguments, &kind, frame, at),
            Node::Method { owner, name, arguments } => self.method(owner, name, arguments, expression, &kind, frame),
            Node::MethodReference { owner, .. } => {
                let owner = self.object(owner, frame)?;
                self.method_closure(&kind, owner, at)
            }
            Node::StaticMethod { class, name, arguments } => self.static_method(class, name, arguments, expression, &kind, frame),
            Node::Function { name, fallback, arguments } => {
                let name = self.project.function(at, name, fallback.as_deref())?;
                self.function(&name, arguments, &kind, frame, at)
            }
            Node::Invoke { callee, arguments } => {
                let is_yielded = std::ptr::eq(self.yielded, expression);
                self.invoke(callee, arguments, is_yielded, frame, at)
            }
            Node::Unknown(value) => {
                self.assume_unknown(value, at);
                Ok(OPAQUE.into())
            }
            Node::Exit => Err(process_exit::refusal(at)),
            Node::Unsupported(reason) => unsupported(at, reason),
            Node::Unpack(_) => unsupported(at, "argument unpacking"),
            Node::Reference { variable, .. } => self.expression(variable, frame),
        }
    }

    pub(super) fn quiet(&mut self, expression: &Expr, frame: &Rc<Frame>) -> Result<String> {
        let Node::Property { owner, name, nullsafe } = &expression.node else {
            self.check_quiet_element(expression, frame)?;
            return self.expression(expression, frame);
        };
        let kind = self.expression_type(expression, &frame.environment)?;

        self.property(owner, name, *nullsafe, &kind, true, frame)
    }
}

pub(super) fn mentions_this(function: &Function) -> bool {
    function.body.iter().any(|statement| {
        statement.any(&mut |node| match node {
            Node::Variable(name) => name == "this",
            Node::Closure(inner) => mentions_this(inner),
            _ => false,
        })
    })
}
