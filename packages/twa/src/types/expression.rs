use super::data::is_null_test;
use super::declared::constant_type;
use super::environment::Environment;
use super::kind::Kind;
use super::shape::{Objects, Type};
use super::static_method::await_result;
use super::syntax::is_mutex;
use super::{STANDARD_OBJECT, Types, UNTYPED, is_replaying};
use crate::ast::{Argument, Expr, Node, Operator};
use crate::error::{Error, Result};
use crate::process_exit;
use std::collections::HashMap;
use std::rc::Rc;

impl<'a> Types<'a> {
    pub fn of(&self, expression: &Expr, environment: &Rc<Environment>) -> Result<Type> {
        let at = &expression.at;
        let of = |expression: &Expr| self.of(expression, environment);
        let operation = |kind: Kind, operands: &[&Expr]| self.operation(kind, operands, environment);

        Ok(match &expression.node {
            Node::Int(_) => Kind::Int.into(),
            Node::Float(_) => Type::opaque("float"),
            Node::String(_) => Kind::String.into(),
            Node::Interpolated(_) => operation(Kind::String, &expression.children())?,
            Node::InstanceOf(value, _) if of(value)?.kind == Kind::Mixed => Type::opaque("bool"),
            Node::Bool(_) | Node::InstanceOf(..) => Kind::Bool.into(),
            Node::Null => Kind::Null.into(),
            Node::StaticVariable(name) => self.static_variable(name, environment)?,
            Node::StaticProperty { class, name } => match self.shared_property(at, class, name, environment)? {
                Some((kind, _)) => kind,
                None => constant_type(self.static_property(at, class, name, environment))?,
            },
            Node::ClassConstant { class, name } => {
                let owner = if ["self", "static"].contains(&class.as_str()) { environment.constant_scope(expression) } else { class };
                self.project.check_constant(at, &environment.scope, owner, name)?;
                if self.project.is_case(owner, name)? {
                    Type::of_class(Kind::Enum, owner)
                } else {
                    constant_type(self.project.evaluate(expression, environment.constant_scope(expression)))?
                }
            }
            Node::ClassOf(_) => Type::opaque("string"),
            Node::Clone(value) => {
                let kind = of(value)?;
                match &kind.class {
                    Some(class) if !kind.nullable && kind.kind == Kind::Object => {
                        if self.project.is_own(class) {
                            Type { nullable: false, ..kind.clone() }
                        } else {
                            Type::opaque(class)
                        }
                    }
                    _ => return Err(Error::at(at, "Unsupported expression")),
                }
            }
            Node::Array(items) if items.is_empty() => Type::list(None),
            Node::Array(items) if self.has_unknown_key(items.iter().flatten().filter_map(|item| item.key.as_ref()), environment)? => Type::opaque("array"),
            Node::Array(items) => {
                let element = self.join_all(items.iter().flatten().map(|item| &item.value), environment)?;
                let mut is_data = self.is_unknown(&element)?;
                for item in items.iter().flatten() {
                    is_data = is_data && self.is_item(&self.of(&item.value, environment)?)?;
                }
                let mixed_objects = element.objects == Objects::Unknown;
                let mut array = Type::list(Some(if is_data { Type::opaque(UNTYPED) } else { element }));
                let mut keys = vec![];
                for (position, item) in items.iter().flatten().enumerate() {
                    if let Some(key) = item.key.as_ref().map_or_else(|| Some(position.to_string()), |key| literal_key(&key.node)) {
                        keys.push((key, self.of(&item.value, environment)?));
                    }
                }
                if keys.len() == items.len() {
                    array.keys = Some(Rc::new(keys));
                }
                if mixed_objects {
                    let mut fields = indexmap::IndexMap::new();
                    for (index, item) in items.iter().flatten().enumerate() {
                        let key = match item.key.as_ref().map(|key| &key.node) {
                            None => index.to_string(),
                            Some(Node::String(key)) => key.clone(),
                            Some(Node::Int(key)) => key.to_string(),
                            _ => return Ok(Type { objects: Objects::Unknown, ..array }),
                        };
                        fields.insert(key, self.of(&item.value, environment)?.objects);
                    }
                    fields.retain(|_, objects| *objects != Objects::None);
                    array.objects = Objects::Keys(Rc::new(fields.into_iter().collect()));
                }
                array
            }
            Node::Variable(name) => self.variable(name, environment)?,
            Node::Assign(_, value) => of(value)?,
            Node::Compound(Operator::Coalesce, left, right) => of(left)?.join(of(right)?),
            Node::Compound(Operator::Concat, left, right) => operation(Kind::String, &[left, right])?,
            Node::Compound(_, target, _) | Node::Increment { target, .. } if of(target)?.kind == Kind::Never => Kind::Never.into(),
            Node::Compound(operator, left, right) => self.arithmetic(*operator, left, right, environment)?,
            Node::Increment { target, .. } if of(target)?.is_text_or_unknown() => Type::opaque(UNTYPED),
            Node::Increment { target, step, prefix } => {
                let kind = operation(Kind::Int, &[target])?;
                Type { nullable: kind.nullable || (!prefix || *step < 0) && of(target)?.nullable, ..kind }
            }
            Node::Property { owner, nullsafe: true, .. } if of(owner)?.kind == Kind::Null => Kind::Null.into(),
            Node::Property { owner, name, nullsafe: false } if let Some(read) = self.hooked_read(at, owner, name, environment)? => of(&read)?,
            Node::Property { owner, name, nullsafe } => {
                let kind = self.fetch(at, owner, name, environment)?;
                let is_null_too = *nullsafe || of(owner)?.is_a_nullable_enum();
                if is_null_too { kind.or_null() } else { kind }
            }
            Node::Index { array, key } => {
                let array = of(array)?;
                if array.kind == Kind::Opaque && array.class.as_deref() == Some(UNTYPED) {
                    return Ok(Type { decoded: array.decoded, ..Type::opaque(UNTYPED) });
                }
                if array.kind == Kind::Never && self.active.borrow().is_empty() {
                    return Ok(array);
                }
                if let Some(known) = key.as_ref().and_then(|key| array.key(&literal_key(&key.node)?)) {
                    return Ok(known);
                }
                match array.is_opaque() || self.has_unknown_key(key.as_deref().into_iter(), environment)? {
                    true if array.is_plain() && !array.is_opaque() => Type { decoded: array.is_held(), ..Type::opaque(UNTYPED) },
                    true => Type { decoded: array.is_held(), ..Kind::Opaque.into() },
                    false => array.at_key(key.as_deref(), usize::MAX),
                }
            }
            Node::Yield(None) => Kind::Null.into(),
            Node::Yield(Some(value)) => yielded(of(value)?),
            Node::YieldFrom(value) if of(value)?.kind == Kind::Array => Kind::Null.into(),
            Node::YieldFrom(value) => of(value)?.element_or_mixed(),
            Node::Binary(Operator::Coalesce, left, right) => {
                let (left, right) = (of(left)?, of(right)?);
                if left.kind == Kind::Null { right } else { Type { nullable: false, ..left }.join(right) }
            }
            Node::Binary(Operator::Concat, left, right) => operation(Kind::String, &[left, right])?,
            Node::Binary(Operator::Divide, ..) if self.project.evaluate(expression, environment.constant_scope(expression)).is_ok() => Kind::Int.into(),
            Node::Binary(
                operator @ (Operator::Add
                | Operator::Subtract
                | Operator::Multiply
                | Operator::Divide
                | Operator::Modulo
                | Operator::Power
                | Operator::BitAnd
                | Operator::BitOr
                | Operator::BitXor
                | Operator::ShiftLeft
                | Operator::ShiftRight
                | Operator::Spaceship),
                left,
                right,
            ) => self.arithmetic(*operator, left, right, environment)?,
            Node::Binary(Operator::And, left, _) if self.absent_test(left, environment)? == Some(false) => Kind::Bool.into(),
            Node::Binary(_, left, right) if self.class_test(expression, environment)?.is_some() => {
                operation(Kind::Bool, &[left, right]).map(|_| Kind::Bool.into())?
            }
            Node::Binary(Operator::And | Operator::Or, left, right) => {
                of(left)?;
                of(right)?;
                Kind::Bool.into()
            }
            Node::Binary(Operator::Identical | Operator::NotIdentical, left, right) if is_null_test(&of(left)?, &of(right)?) => Kind::Bool.into(),
            Node::Binary(operator, left, right) if !self.knows(*operator, left, right, environment)? => Type::opaque("bool"),
            Node::Binary(_, left, right) => operation(Kind::Bool, &[left, right])?,
            Node::Negate(value) => self.arithmetic(Operator::Multiply, value, value, environment)?,
            Node::Cast(crate::ast::Cast::Object, value) => match of(value)? {
                kind if kind.kind == Kind::Object && !kind.nullable => kind,
                kind if kind.is_plain() || self.is_data(&kind)? || kind.kind == Kind::Array && kind.element.is_none() => Type::opaque(STANDARD_OBJECT),
                kind => return Err(Error::at(at, format!("Unsupported conversion of the type {} to an object", kind.kind))),
            },
            Node::Cast(crate::ast::Cast::Int, value) if of(value)?.kind == Kind::Mixed => Type::opaque("int"),
            Node::Cast(crate::ast::Cast::Int, value) => {
                let is_known = of(value)?.kind != Kind::String || self.converts_to_integer(value, environment);
                if is_known { operation(Kind::Int, &[value])? } else { Type::opaque("int") }
            }
            Node::Cast(crate::ast::Cast::Float, value) => {
                of(value)?;
                Type::opaque("float")
            }
            Node::Cast(crate::ast::Cast::Array, value) => {
                let kind = of(value)?;
                match kind.kind {
                    Kind::Array => Type { nullable: false, ..kind },
                    Kind::Opaque => Type::opaque("array"),
                    Kind::Null => Type::list(None),
                    _ => Type::list(Some(Type { nullable: false, ..kind })),
                }
            }
            Node::Not(value) | Node::Empty(value) | Node::Cast(crate::ast::Cast::Bool, value) => {
                of(value)?;
                Kind::Bool.into()
            }
            Node::Cast(crate::ast::Cast::String, value) => operation(Kind::String, &[value])?,
            Node::Isset(values) => {
                values.iter().try_for_each(|value| of(value).map(drop))?;
                Kind::Bool.into()
            }
            Node::Ternary { condition, then, otherwise } => match self.absent_test(condition, environment)? {
                Some(true) => of(then)?,
                Some(false) => of(otherwise)?,
                None if repeats(condition, then) => Type { nullable: false, ..of(then)? }.join(of(otherwise)?),
                None => of(then)?.join(of(otherwise)?),
            },
            Node::Match { subject, arms, default } => {
                let mut live = vec![];
                for arm in arms {
                    if !matches!(subject.node, Node::Bool(true)) || !self.is_dead(&arm.conditions, environment)? {
                        live.push(&arm.body);
                    }
                }
                self.join_all(live.into_iter().chain(default.as_deref()), environment)?
            }
            Node::Throw(_) => Kind::Never.into(),
            Node::Closure(function) => {
                let called = self.referenced_method(function, environment)?.unwrap_or_else(|| environment.child(function));
                Type { closures: vec![called], ..Kind::Closure.into() }
            }
            Node::New { class, arguments } => {
                self.learn_promoted(class, arguments, environment)?;
                self.created(at, class, environment)?
            }
            Node::Method { owner, name, arguments } => self.method(at, owner, name, arguments, environment)?,
            Node::MethodReference { owner, name } => {
                let owner = of(owner)?;
                let Some(class) = owner.class.as_ref().filter(|_| owner.kind == Kind::Object) else {
                    return Err(Error::at(at, format!("Unsupported callable of the type {}", owner.kind)));
                };
                let method = self.project.called_method(at, &environment.scope, class, name)?;
                Type { closures: vec![Environment::new(class, method.scope.clone(), method, HashMap::new(), None)], ..Kind::Closure.into() }
            }
            node if is_replaying(node) => Kind::Bool.into(),
            Node::StaticMethod { class, name, arguments } => {
                self.built(expression, self.static_method(at, class, name, arguments, environment)?, environment)?
            }
            Node::Function { name, fallback, arguments } => self.function(&self.project.function(at, name, fallback.as_deref())?, arguments, environment)?,
            Node::Invoke { callee, arguments } => {
                let callee = of(callee)?;
                if let (Kind::Object, Some(class)) = (callee.kind, &callee.class) {
                    return self.user_method(at, class, "__invoke", arguments, environment);
                }
                if callee.kind != Kind::Closure || callee.closures.is_empty() {
                    return Err(Error::at(at, "The called closure is not known"));
                }
                let generators = callee.closures.iter().filter(|closure| closure.function.is_generator()).count();
                if generators != 0 && generators != callee.closures.len() {
                    return Err(Error::at(at, "Unsupported call of closures of which only some are generators"));
                }
                let mut returned = Type::from(Kind::Never);
                for closure in &callee.closures {
                    returned = returned.join(match self.call_of_reference(&closure.function, arguments, expression) {
                        Some(call) => of(&call)?,
                        None => self.returned(closure)?,
                    });
                }
                if generators != 0 { Type::containing(Kind::Generator, Some(returned)) } else { returned }
            }
            Node::Unknown(_) => Type::opaque("string"),
            Node::Exit => return Err(process_exit::refusal(at)),
            Node::Unsupported(reason) => return Err(Error::at(at, format!("Unsupported {reason}"))),
            Node::Unpack(_) => return Err(Error::at(at, "Unsupported argument unpacking")),
            Node::Reference { variable, method, parameter } => {
                let class = &environment.class;
                let (written, _) = self.guarded(format!("reference {class}::{method}${parameter}"), || {
                    let method = self.project.method_at(at, class, method)?;
                    let given = Argument { name: Some(parameter.clone()), value: (**variable).clone() };
                    self.variable(parameter, &self.call(class, &method, &[given], environment)?)
                })?;
                self.of(variable, environment)?.join(written)
            }
        })
    }
}

fn repeats(condition: &Expr, then: &Expr) -> bool {
    match (&condition.node, &then.node) {
        (Node::Assign(target, _), Node::Variable(_)) => repeats(target, then),
        (Node::Variable(tested), Node::Variable(read)) => tested == read,
        (Node::String(tested), Node::String(read)) => tested == read,
        (Node::Int(tested), Node::Int(read)) => tested == read,
        (Node::Property { owner: tested, name, .. }, Node::Property { owner: read, name: other, .. }) => name == other && repeats(tested, read),
        (Node::Index { array: tested, key: Some(key) }, Node::Index { array: read, key: Some(other) }) => repeats(tested, read) && repeats(key, other),
        _ => false,
    }
}

pub(super) fn literal_key(key: &Node) -> Option<String> {
    match key {
        Node::String(key) => Some(key.clone()),
        Node::Int(key) => Some(key.to_string()),
        _ => None,
    }
}

pub fn is_unknown_array(kind: &Type) -> bool {
    kind.kind == Kind::Opaque && kind.class.as_deref() == Some("array")
}

fn yielded(value: Type) -> Type {
    match value.kind {
        Kind::Promise | Kind::Scope | Kind::Generator | Kind::Deferred if value.nullable => value.element_or_mixed().or_null(),
        Kind::Promise | Kind::Scope | Kind::Generator | Kind::Deferred => value.element_or_mixed(),
        Kind::Object if is_mutex(&value) => await_result(),
        _ => value,
    }
}
