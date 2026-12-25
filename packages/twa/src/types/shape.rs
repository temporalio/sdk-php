use super::environment::Environment;
use super::expression::literal_key;
use super::kind::Kind;
use super::{ENCODED_VALUES, NUMBER, UNTYPED, VALUES, VALUES_INTERFACE};
use crate::api::limits::Limits;
use crate::ast::Expr;
use serde_json::Value;
use std::rc::Rc;

const NUMBERS: [&str; 6] = ["int", "float", "bool", "true", "false", NUMBER];

#[derive(Clone, Debug, Default, PartialEq)]
pub enum OperationId {
    #[default]
    Generated,
    Explicit(String),
    Unknown,
    Foreign,
}

#[derive(Clone, Debug, Default)]
pub struct StubOptions {
    pub id: OperationId,
    pub is_built: bool,
    pub is_abandoned: bool,
    pub cancellation: Option<i64>,
    pub attempts: Option<i64>,
    pub unknown_attempts: bool,
    pub mixes_attempts: bool,
    pub limits: Limits,
    pub local: bool,
    pub mixes_local: bool,
    pub workflow: Option<String>,
    pub endpoint: OperationId,
    pub service: OperationId,
}

#[derive(Clone, Default, PartialEq)]
pub enum Objects {
    #[default]
    None,
    One(String),
    Each(Rc<Objects>),
    Keys(Rc<Vec<(String, Objects)>>),
    Unknown,
}

#[derive(Clone)]
pub struct Type {
    pub objects: Objects,
    pub kind: Kind,
    pub class: Option<String>,
    pub element: Option<Rc<Type>>,
    pub options: StubOptions,
    pub closures: Vec<Rc<Environment>>,
    pub nullable: bool,
    pub hides_null: bool,
    pub classes: Vec<String>,
    pub keys: Option<Rc<Vec<(String, Type)>>>,
    pub decoded: bool,
    pub mixes_data: bool,
    pub values: Option<Rc<Vec<Value>>>,
}

impl From<Kind> for Type {
    fn from(kind: Kind) -> Self {
        Self {
            objects: Objects::None,
            kind,
            class: None,
            element: None,
            options: StubOptions::default(),
            closures: vec![],
            nullable: false,
            hides_null: false,
            classes: vec![],
            keys: None,
            decoded: false,
            mixes_data: false,
            values: None,
        }
    }
}

impl Type {
    pub fn of_class(kind: Kind, class: impl Into<String>) -> Self {
        let class = class.into();
        let objects = if kind == Kind::Object { Objects::One(class.clone()) } else { Objects::None };
        Self { objects, class: Some(class), ..kind.into() }
    }

    pub fn containing(kind: Kind, element: Option<Self>) -> Self {
        Self { element: element.map(Rc::new), ..kind.into() }
    }

    pub fn opaque(class: impl Into<String>) -> Self {
        Self::of_class(Kind::Opaque, class)
    }

    pub fn promise(element: impl Into<Self>) -> Self {
        Self::containing(Kind::Promise, Some(element.into()))
    }

    pub fn list(element: Option<Self>) -> Self {
        let objects = match element.as_ref().map(|item| &item.objects) {
            None | Some(Objects::None) => Objects::None,
            Some(Objects::Unknown) => Objects::Unknown,
            Some(item) => Objects::Each(Rc::new(item.clone())),
        };
        Self { objects, ..Self::containing(Kind::Array, element) }
    }

    pub fn or_null(self) -> Self {
        Self { nullable: true, hides_null: true, ..self }
    }

    pub fn closure(&self) -> Option<&Rc<Environment>> {
        match &self.closures[..] {
            [closure] => Some(closure),
            _ => None,
        }
    }

    pub fn is(&self, kinds: &[Kind]) -> bool {
        kinds.contains(&self.kind)
    }

    pub fn is_static(&self) -> bool {
        self.is(&[Kind::Activity, Kind::Nexus, Kind::ContinueAsNew, Kind::Logger]) && self.classes.is_empty()
    }

    pub fn unknown(declared: &Self) -> Self {
        let class = declared.class.clone().unwrap_or_else(|| declared.kind.to_string());

        Self { nullable: declared.nullable, hides_null: declared.nullable, ..Self::opaque(class) }
    }

    pub fn is_untyped(&self) -> bool {
        self.kind == Kind::Opaque && self.class.as_deref() == Some(UNTYPED)
    }

    pub fn is_opaque(&self) -> bool {
        self.kind == Kind::Opaque || self.kind == Kind::Array && self.element.as_ref().is_some_and(|element| element.is_opaque())
    }

    pub fn is_number(&self) -> bool {
        match (self.kind, self.class.as_deref()) {
            (Kind::Int | Kind::Bool | Kind::Null, _) => true,
            (Kind::Opaque, Some(class)) => NUMBERS.contains(&class),
            _ => false,
        }
    }

    pub fn is_bool(&self) -> bool {
        self.kind == Kind::Bool || self.kind == Kind::Opaque && matches!(self.class.as_deref(), Some("bool" | "true" | "false"))
    }

    pub fn is_text_or_unknown(&self) -> bool {
        self.kind == Kind::String || self.kind == Kind::Opaque && self.class.as_deref() == Some(UNTYPED)
    }

    pub fn decoded(self) -> Self {
        Self { decoded: true, ..self }
    }

    pub fn is_scalar(&self) -> bool {
        match (self.kind, self.class.as_deref()) {
            (Kind::Null | Kind::Bool | Kind::Int | Kind::String | Kind::Enum, _) => true,
            (Kind::Opaque, Some(class)) => matches!(class, "int" | NUMBER | "string" | "bool" | "float" | "null" | "true" | "false"),
            _ => false,
        }
    }

    pub fn may_hold_known_object(&self) -> bool {
        self.objects != Objects::None || self.is(&[Kind::Object, Kind::Closure, Kind::Mixed, Kind::Ambiguous])
    }

    pub fn is_held(&self) -> bool {
        self.is_scalar()
            || self.kind == Kind::Opaque && self.decoded
            || self.kind == Kind::Mixed && self.objects == Objects::None
            || self.kind == Kind::Array && self.element.as_ref().is_none_or(|element| element.is_held())
    }

    pub fn is_plain(&self) -> bool {
        match (self.kind, &self.element, self.class.as_deref()) {
            (Kind::Int | Kind::String | Kind::Bool | Kind::Null, ..) => true,
            (Kind::Array, Some(element), _) => element.is_plain(),
            (Kind::Opaque, _, Some(class)) => class != UNTYPED && VALUES.contains(&class),
            _ => false,
        }
    }

    pub fn holds_handle(&self) -> bool {
        self.is(&[Kind::Promise, Kind::Deferred, Kind::Scope, Kind::Activity, Kind::Child, Kind::External, Kind::Nexus, Kind::NexusHandle, Kind::ContinueAsNew])
            || self.element.as_ref().is_some_and(|element| element.holds_handle())
            || self.keys.iter().flat_map(|keys| keys.iter()).any(|(_, kind)| kind.kind == Kind::Ambiguous || kind.holds_handle())
    }

    pub(super) fn is_a_nullable_enum(&self) -> bool {
        self.kind == Kind::Enum && self.nullable
    }

    pub fn without_keys(self) -> Self {
        Self { keys: None, ..self }
    }

    pub fn key(&self, key: &str) -> Option<Self> {
        self.keys.as_ref()?.iter().rfind(|(name, _)| name == key).map(|(_, kind)| kind.clone())
    }

    pub fn element_or_mixed(&self) -> Self {
        match &self.element {
            Some(element) => (**element).clone(),
            None if self.kind == Kind::Opaque => Kind::Opaque.into(),
            None => Kind::Mixed.into(),
        }
    }

    pub fn at_key(&self, key: Option<&Expr>, position: usize) -> Self {
        let literal = match key.map(|key| &key.node) {
            None => Some(position.to_string()),
            Some(key) => literal_key(key),
        };
        if let Some(known) = literal.and_then(|key| self.key(&key)) {
            return known;
        }
        let element = self.element_or_mixed();
        let has_null = element.is(&[Kind::Null, Kind::Mixed, Kind::Never]) || element.kind == Kind::Opaque && !element.is_plain();

        if has_null { element } else { element.or_null() }
    }

    pub fn is_input(&self) -> bool {
        self.kind == Kind::Opaque && matches!(self.class.as_deref(), Some(VALUES_INTERFACE | ENCODED_VALUES))
    }

    pub fn tells_null(&self) -> bool {
        self.kind == Kind::Opaque && matches!(self.class.as_deref(), Some("int" | "string" | "bool" | "float" | "array")) && !self.hides_null
    }

    pub fn is_known_text(&self) -> bool {
        self.kind == Kind::String && !self.nullable
    }

    pub(super) fn depth(&self) -> usize {
        let keys = self.keys.iter().flat_map(|keys| keys.iter().map(|(_, kind)| kind.depth())).max();

        self.element.iter().map(|element| element.depth()).chain(keys).max().map_or(0, |depth| depth + 1)
    }

    pub(super) fn with_unknown_elements(self) -> Self {
        match self.kind {
            Kind::Array if self.element.is_none() => Self { element: Some(Rc::new(Kind::Mixed.into())), ..self },
            _ => self,
        }
    }

    pub fn input(values: Option<Rc<Vec<Value>>>) -> Self {
        Self { values, ..Self::opaque(VALUES_INTERFACE) }
    }

    pub fn shape(fields: Vec<(String, Self)>) -> Self {
        let element = fields.iter().map(|(_, kind)| kind.clone()).reduce(Self::join);
        Self { keys: Some(Rc::new(fields)), ..Self::list(element) }
    }
}

pub fn settled(value: Type) -> Type {
    if value.is(&[Kind::Promise, Kind::Scope]) || value.kind == Kind::Ambiguous && value.element.is_some() { value.element_or_mixed() } else { value }
}

pub fn holds_generator(kind: &Type) -> bool {
    let mut items = kind.element.as_deref().into_iter().chain(kind.keys.iter().flat_map(|keys| keys.iter().map(|(_, item)| item)));

    kind.kind == Kind::Generator || kind.kind == Kind::Array && items.any(holds_generator)
}
