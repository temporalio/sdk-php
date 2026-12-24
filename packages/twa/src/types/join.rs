use super::environment::Environment;
use super::kind::Kind;
use super::shape::{Objects, OperationId, StubOptions, Type};
use super::{ENCODED_VALUES, NUMBER, Types, UNTYPED, VALUES};
use crate::ast::Expr;
use crate::error::Result;
use crate::operation_names::SOME_OPERATION;
use std::rc::Rc;

pub const MIXED_CANCELLATION: i64 = -1;
const HANDLES: [Kind; 15] = [
    Kind::Object,
    Kind::Enum,
    Kind::Closure,
    Kind::Generator,
    Kind::Promise,
    Kind::Deferred,
    Kind::Scope,
    Kind::Activity,
    Kind::Child,
    Kind::External,
    Kind::Nexus,
    Kind::NexusHandle,
    Kind::ContinueAsNew,
    Kind::Logger,
    Kind::Ambiguous,
];

impl Type {
    pub fn join(self, other: Self) -> Self {
        let arrays = self.kind == Kind::Array && other.kind == Kind::Array;
        let objects = if self.objects == other.objects || arrays && other.element.is_none() {
            self.objects.clone()
        } else if arrays && self.element.is_none() {
            other.objects.clone()
        } else {
            Objects::Unknown
        };
        let is_decoded = self.is_held() && other.is_held();
        match (self.kind, other.kind) {
            (Kind::Never, _) => return other,
            (_, Kind::Never) | (Kind::Null, Kind::Null) => return self,
            (Kind::Null, _) => return other.or_null(),
            (_, Kind::Null) => return self.or_null(),
            (Kind::Opaque, Kind::Opaque) if self.class == other.class => {
                return Self {
                    objects,
                    values: self.values.filter(|values| Some(values) == other.values.as_ref()),
                    element: self.element.filter(|element| other.element.is_some_and(|other| element.is_as_known_as(&other))),
                    nullable: self.nullable || other.nullable,
                    decoded: is_decoded,
                    hides_null: self.hides_null || other.hides_null,
                    ..self
                };
            }
            (Kind::Opaque, kind) | (kind, Kind::Opaque) => {
                let (class, known) = if self.kind == Kind::Opaque { (&self.class, &other) } else { (&other.class, &self) };
                let is_same = class.as_deref() == Some(kind.to_string().as_str());
                let is_float = kind == Kind::Mixed && class.as_deref() == Some("float") && known.class == *class;
                let nullable = self.nullable || other.nullable;
                let joined = match () {
                    _ if is_same => Type::opaque(kind.to_string()),
                    _ if self.is_int_or_float() && other.is_int_or_float() => Type::opaque(NUMBER),
                    _ if is_float => Type::opaque("float"),
                    _ if self.holds_data() && other.holds_data() => Type::opaque(UNTYPED),
                    _ => Kind::Opaque.into(),
                };
                return Self { objects, nullable, hides_null: self.hides_null || other.hides_null, decoded: is_decoded, ..joined };
            }
            (left, right) if left != right && (self.is_opaque() || other.is_opaque()) => {
                return Self { objects, nullable: self.nullable || other.nullable, decoded: is_decoded, ..Kind::Opaque.into() };
            }
            (Kind::Promise, Kind::Scope) | (Kind::Scope, Kind::Promise) => {
                let element = self.element_or_mixed().join(other.element_or_mixed());
                return Self { objects, nullable: self.nullable || other.nullable, ..Type::containing(Kind::Ambiguous, Some(element)) };
            }
            (left, right) if left != right => {
                let kind = if self.is(&HANDLES) || other.is(&HANDLES) { Kind::Ambiguous } else { Kind::Mixed };
                let known = |kind: &Self| kind.kind == Kind::Promise || kind.kind == Kind::Object && kind.class.is_some() || !kind.classes.is_empty();
                let classes = if known(&self) && known(&other) { object_classes(&[&self, &other]) } else { vec![] };
                let mixes_data = self.is_known_data() && other.is_known_data();
                return Self { objects, classes, mixes_data, ..kind.into() };
            }
            _ => {}
        }
        let element = match (&self.element, &other.element) {
            (Some(left), Some(right)) => Some(Rc::new((**left).clone().join((**right).clone()))),
            (left, right) => left.clone().or_else(|| right.clone()),
        };
        let mut closures: Vec<Rc<Environment>> = vec![];
        if !self.closures.is_empty() && !other.closures.is_empty() {
            for closure in self.closures.iter().chain(&other.closures) {
                if !closures.iter().any(|known| Rc::ptr_eq(&known.function, &closure.function)) {
                    closures.push(closure.clone());
                }
            }
        }
        let keys = match (&self.keys, &other.keys) {
            (Some(left), Some(right)) if left.len() == right.len() && left.iter().all(|(name, _)| other.key(name).is_some()) => Some(Rc::new(
                left.iter().map(|(name, kind)| (name.clone(), kind.clone().join(other.key(name).unwrap_or_else(|| Kind::Never.into())))).collect(),
            )),
            _ => None,
        };
        let mut classes = object_classes(&[&self, &other]);
        let is_activity = self.kind == Kind::Activity;
        if is_activity && [&self, &other].iter().any(|side| side.class.is_none() && side.classes.is_empty()) && !classes.is_empty() {
            classes.push(String::new());
        }
        if !is_activity && self.kind != Kind::Object || classes.len() < 2 {
            classes.clear();
        }

        Self {
            decoded: is_decoded,
            mixes_data: self.mixes_data && other.mixes_data,
            objects,
            kind: self.kind,
            class: self.class.filter(|class| Some(class) == other.class.as_ref()),
            element,
            options: StubOptions {
                id: same(self.options.id, other.options.id),
                endpoint: same(self.options.endpoint, other.options.endpoint),
                service: same(self.options.service, other.options.service),
                cancellation: if self.options.cancellation == other.options.cancellation { self.options.cancellation } else { Some(MIXED_CANCELLATION) },
                is_abandoned: self.options.is_abandoned && other.options.is_abandoned,
                mixes_attempts: self.options.mixes_attempts
                    || other.options.mixes_attempts
                    || (self.options.attempts, self.options.unknown_attempts) != (other.options.attempts, other.options.unknown_attempts),
                limits: self.options.limits.joined(&other.options.limits),
                workflow: self.options.workflow.zip(other.options.workflow).map(|(left, right)| if left == right { left } else { SOME_OPERATION.into() }),
                mixes_local: self.options.mixes_local || other.options.mixes_local || self.options.local != other.options.local,
                ..self.options
            },
            closures,
            nullable: self.nullable || other.nullable,
            hides_null: self.hides_null || other.hides_null,
            classes,
            keys,
            values: None,
        }
    }
}

impl<'a> Types<'a> {
    pub(super) fn join_all<'b>(&self, values: impl Iterator<Item = &'b Expr>, environment: &Rc<Environment>) -> Result<Type> {
        let mut result = Type::from(Kind::Never);
        for value in values {
            result = result.join(self.of(value, environment)?);
        }

        Ok(result)
    }
}

impl Type {
    pub(super) fn holds_data(&self) -> bool {
        match (self.kind, self.class.as_deref()) {
            (Kind::Opaque, class) => class.is_some_and(|class| VALUES.contains(&class) || class == ENCODED_VALUES),
            (Kind::Array, _) => match (&self.keys, &self.element) {
                (Some(keys), _) => keys.iter().all(|(_, value)| value.holds_data()),
                (None, element) => element.as_ref().is_none_or(|element| element.holds_data()),
            },
            (kind, _) => matches!(kind, Kind::Int | Kind::String | Kind::Bool | Kind::Null) || self.mixes_data,
        }
    }

    fn is_int_or_float(&self) -> bool {
        self.kind == Kind::Int || self.kind == Kind::Opaque && matches!(self.class.as_deref(), Some("int" | "float" | NUMBER))
    }

    pub(super) fn join_written(self, other: Self) -> Self {
        let hides_null = [&self, &other].iter().any(|side| side.kind == Kind::Opaque && side.hides_null);

        Self { hides_null, ..self.join(other) }
    }
}

fn same(id: OperationId, other: OperationId) -> OperationId {
    if id == other { id } else { OperationId::Unknown }
}

fn object_classes(kinds: &[&Type]) -> Vec<String> {
    let mut classes: Vec<String> =
        kinds.iter().filter(|kind| kind.kind != Kind::Promise).flat_map(|kind| kind.class.iter().chain(&kind.classes).cloned()).collect();
    classes.sort();
    classes.dedup();

    classes
}
