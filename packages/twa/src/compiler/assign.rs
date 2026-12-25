use super::expression_type::is_literal;
use super::forget::Call;
use super::initialized::is_this;
use super::{Compiler, NULL, OPAQUE, PROPERTY_ORIGIN, place, unsupported};
use crate::ast::{At, Expr, Function, Item, Node};
use crate::error::Result;
use crate::routine::{Frame, Place};
use crate::tla;
use crate::types::{Kind, Type, is_unknown_array};
use std::rc::Rc;

pub(super) enum Key<'e> {
    Late(&'e Expr),
    Early(&'e Expr, Place),
    Next,
}

pub(super) enum Target<'e> {
    Plain(&'e Expr),
    Element(&'e Expr, Box<Target<'e>>, Key<'e>),
}

impl<'a> Compiler<'a> {
    pub(super) fn assign(&mut self, target: &Expr, value: String, kind: &Type, frame: &Rc<Frame>) -> Result<()> {
        let at = &target.at;
        match &target.node {
            Node::Variable(name) => self.write(name, value, frame, at),
            Node::Property { owner, nullsafe: false, .. } if self.types.of(owner, &frame.environment)?.is_opaque() => {
                self.expression(owner, frame)?;
                self.write_to_unknown_object(kind, at);
                Ok(())
            }
            Node::Property { owner, name, nullsafe: false } => {
                let value = self.check_assigned(owner, name, value, kind, frame, at)?;
                if let Type { kind: Kind::Object, class: Some(class), .. } = self.types.of(owner, &frame.environment)?
                    && let Some(property) = self.project.property(&class, name)?
                {
                    self.types.learn_property(&class, &property, kind.clone())?;
                    if !matches!(&owner.node, Node::Variable(name) if name == "this")
                        && kind.kind == Kind::Array
                        && self.types.declared(property.hint.as_ref())?.kind == Kind::Array
                        && !self.types.documents_elements(&property)?
                    {
                        self.types.learn_elements(&property, kind.clone());
                    }
                }
                self.check_write(owner, name, frame, at)?;
                let owner = self.object(owner, frame)?;
                self.store_property(&owner, name, &value, at)
            }
            Node::Index { .. } => {
                let resolved = self.target(target, false, frame)?;
                self.write_target(&resolved, value, kind, frame)
            }
            Node::Array(items) => {
                let is_unknown = kind.kind == Kind::Opaque;
                let source = self.slot(frame, "list");
                self.store(&source, &value, at)?;
                for (position, item) in items.iter().enumerate() {
                    if let Some(Item { key: Some(key), value }) = item
                        && self.types.of(key, &frame.environment)?.is_opaque()
                    {
                        self.expression(key, frame)?;
                        self.assign(value, OPAQUE.into(), &Kind::Opaque.into(), frame)?;
                    } else if let Some(Item { key, value }) = item {
                        let known = self.listed_element(&source, key.as_ref(), position, frame);
                        let kind = kind.at_key(key.as_ref(), position);
                        let key = match key {
                            Some(key) => {
                                let index = self.expression(key, frame)?;
                                self.key(key, &index, frame)?
                            }
                            None => position.to_string(),
                        };
                        let element = if is_unknown { known } else { format!("Get({}, {key})", self.load(&source)) };
                        self.assign(value, element, &kind, frame)?;
                    }
                }
                Ok(())
            }
            Node::StaticVariable(_) => Ok(()),
            Node::StaticProperty { class, name } => {
                let hint = self.types.static_hint(at, class, name, &frame.environment)?;
                let fits = match &hint {
                    Some(hint) => {
                        self.fits(hint, kind, &frame.environment.scope)? || self.assumes_fit(kind, hint, &format!("the static property ${name}"), at)?
                    }
                    None => true,
                };
                if fits { Ok(()) } else { unsupported(at, "assignment that can fail the type of the static property") }
            }
            _ => unsupported(at, "assignment"),
        }
    }

    pub(super) fn assignment(&mut self, target: &Expr, value: &Expr, frame: &Rc<Frame>) -> Result<String> {
        let kind = self.expression_type(value, &frame.environment)?;
        if kind.is_static() && !matches!(target.node, Node::Index { .. }) && self.types.of(target, &frame.environment)?.is_static() {
            self.static_value(value, frame)?;
            return Ok(NULL.into());
        }
        let early = self.changes(value, frame) || self.changes(target, frame);
        let resolved = self.target(target, early, frame)?;
        let origin = self.origin(value, &kind);
        self.follow_input(value);
        self.follow_input(target);
        let value = self.expression(value, frame)?;
        if kind.kind == Kind::Never {
            return Ok(value);
        }
        self.write_target(&resolved, value.clone(), &kind, frame)?;
        match &target.node {
            Node::Variable(name) => {
                self.variables.insert(name.clone(), origin);
            }
            Node::Property { owner, name, .. } if is_this(owner) => self.record_origin(format!("{PROPERTY_ORIGIN}{name}"), origin),
            _ => {}
        }

        if matches!(target.node, Node::Variable(_)) { self.expression(target, frame) } else { Ok(value) }
    }

    fn write_to_unknown_object(&mut self, written: &Type, at: &At) {
        self.assume_safe("the object that the workflow changes", "the change raises no PHP error", "the change of the object", at);
        let place = place(self.shown(at));
        self.assume(format!("The model assumes that the object that the workflow changes in {place} is not an object that the workflow made."));
        self.calls.push(Call { block: self.block.clone(), gets_known_object: false });
        self.leaks |= written.may_hold_known_object();
        self.unknown_write.get_or_insert_with(|| at.clone());
    }

    pub(super) fn target<'e>(&mut self, expression: &'e Expr, early: bool, frame: &Rc<Frame>) -> Result<Target<'e>> {
        let Node::Index { array, key } = &expression.node else {
            let is_property = matches!(expression.node, Node::Property { .. });
            if early && is_property && expression.any(&mut |node| matches!(node, Node::Index { key: Some(key), .. } if is_computed(key))) {
                return unsupported(&expression.at, "computed key in the owner of an assigned property");
            }
            return Ok(Target::Plain(expression));
        };
        let container = Box::new(self.target(array, early, frame)?);
        let key = match key.as_deref() {
            None => Key::Next,
            Some(key) if early && is_computed(key) => {
                let value = self.expression(key, frame)?;
                let place = self.slot(frame, "key");
                self.store(&place, &value, &key.at)?;
                Key::Early(key, place)
            }
            Some(key) => Key::Late(key),
        };

        Ok(Target::Element(array, container, key))
    }

    fn has_unknown_key(&self, key: &Key, frame: &Rc<Frame>) -> Result<bool> {
        match key {
            Key::Next => Ok(false),
            Key::Late(expression) | Key::Early(expression, _) => Ok(self.types.of(expression, &frame.environment)?.is_opaque()),
        }
    }

    fn key_of(&mut self, key: &Key, frame: &Rc<Frame>) -> Result<Option<String>> {
        let (expression, value) = match key {
            Key::Next => return Ok(None),
            Key::Late(expression) => (*expression, self.expression(expression, frame)?),
            Key::Early(expression, place) => (*expression, self.load(place)),
        };

        self.key(expression, &value, frame).map(Some)
    }

    pub(super) fn read_target(&mut self, target: &Target, frame: &Rc<Frame>) -> Result<String> {
        match target {
            Target::Plain(expression) => self.expression(expression, frame),
            Target::Element(array, container, key) => {
                let current = self.read_target(container, frame)?;
                match self.key_of(key, frame)? {
                    Some(key) => Ok(format!("Get({current}, {key})")),
                    None => unsupported(&array.at, "read of an element without a key"),
                }
            }
        }
    }

    pub(super) fn write_target(&mut self, target: &Target, value: String, kind: &Type, frame: &Rc<Frame>) -> Result<()> {
        match target {
            Target::Plain(expression) => self.assign(expression, value, kind, frame),
            Target::Element(array, container, key) if matches!(base(array).node, Node::StaticProperty { .. } | Node::StaticVariable(_)) => {
                if self.types.of(base(array), &frame.environment)?.class.as_deref() != Some("array") {
                    self.assume_safe("the static value", "the value is an array", "the write to the static value", &array.at);
                }
                self.key_of(key, frame)?;
                self.write_target(container, OPAQUE.into(), &Type::opaque("array"), frame)
            }
            Target::Element(array, container, key) => {
                let holder = self.types.of(array, &frame.environment)?;
                let scalar = tla::string("Cannot use a scalar value as an array");
                if holder.kind == Kind::Int && !holder.nullable {
                    return self.raise("Error", scalar, frame, &array.at).map(drop);
                }
                if holder.kind == Kind::Opaque || self.has_unknown_key(key, frame)? {
                    self.key_of(key, frame)?;
                    let changed = self.changed_array(container, key, &value, kind, frame);
                    if holder.kind == Kind::Opaque && !is_unknown_array(&holder) {
                        self.write_to_unknown_object(kind, &array.at);
                        return self.write_target(container, changed, &holder, frame);
                    }
                    self.leaks |= kind.may_hold_known_object();
                    return self.write_target(container, changed, &Type::opaque("array"), frame);
                }
                let is_unknown = holder.is(&[Kind::Mixed, Kind::Ambiguous]);
                if !is_unknown && !holder.is(&[Kind::Array, Kind::Null, Kind::Never]) {
                    return unsupported(&array.at, format_args!("write into an element of the type {}", holder.kind));
                }
                let uninitialized = self.may_be_uninitialized(base(array), frame)?;
                let mut current = match container.as_ref() {
                    Target::Plain(expression) if uninitialized => self.quiet(expression, frame)?,
                    Target::Element(..) if uninitialized => {
                        return unsupported(&array.at, "write into a nested element of a typed property without a default value");
                    }
                    _ => self.read_target(container, frame)?,
                };
                if is_unknown && !self.pure {
                    let place = self.slot(frame, "container");
                    self.store(&place, &current, &array.at)?;
                    let (failed, written) = (self.next(frame, &array.at), self.next(frame, &array.at));
                    self.branch(&format!("IsScalar({})", self.load(&place)), &failed, &written, &failed, &array.at)?;
                    self.raise("Error", scalar, frame, &array.at)?;
                    self.jump(&written, &written, &array.at)?;
                    current = format!("Container({})", self.load(&place));
                } else if is_unknown {
                    return unsupported(&array.at, "write into an element of a value that can be a scalar in a condition");
                } else if holder.nullable
                    || holder.kind == Kind::Never
                    || uninitialized
                    || matches!(container.as_ref(), Target::Element(..))
                    || is_only_filled(array, &frame.environment.function)
                {
                    current = format!("(IF {current} = Null THEN <<>> ELSE {current})");
                }
                let value = match self.key_of(key, frame)? {
                    Some(key) => format!("Put({current}, {key}, {value})"),
                    None => {
                        self.pushed = true;
                        format!("Push({current}, {value})")
                    }
                };
                self.write_target(container, value, &Type::list(Some(kind.clone())), frame)
            }
        }
    }
}

fn is_computed(key: &Expr) -> bool {
    !is_literal(key) && !matches!(key.node, Node::Variable(_))
}

fn is_only_filled(array: &Expr, function: &Function) -> bool {
    let Node::Variable(name) = &array.node else { return false };
    let is_assigned = |node: &Node| matches!(node, Node::Assign(target, _) if matches!(&target.node, Node::Variable(other) if other == name));

    !function.body.iter().any(|statement| statement.any(&mut |node| is_assigned(node)))
}

pub(crate) fn base(expression: &Expr) -> &Expr {
    match &expression.node {
        Node::Index { array, .. } => base(array),
        _ => expression,
    }
}
