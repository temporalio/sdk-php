use crate::ast::{Argument, At, Expr, Item, Node, Operator, Statement};
use crate::prelude::PRELUDE;
use crate::types::{Environment, Types, statements};
use serde_json::Value;
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

const SAME_ELEMENTS: [&str; 19] = [
    "array_filter",
    "array_filter_by_both",
    "array_filter_by_key",
    "array_filter_true",
    "array_merge",
    "array_reverse",
    "array_slice",
    "array_unique",
    "array_values",
    "arsort",
    "asort",
    "krsort",
    "ksort",
    "rsort",
    "shuffle",
    "sort",
    "uasort",
    "uksort",
    "usort",
];
const ONE_ELEMENT: [&str; 6] = ["array_pop", "array_shift", "current", "end", "next", "reset"];

#[derive(Clone)]
pub(super) struct Origin {
    pub value: Expr,
    pub environment: Rc<Environment>,
}

#[derive(Default)]
pub(super) struct Origins {
    pub found: Vec<Origin>,
    pub is_open: bool,
}

pub(super) struct Search<'t, 'a> {
    pub types: &'t Types<'a>,
    pub active: RefCell<HashSet<String>>,
}

impl Origins {
    pub fn open() -> Self {
        Self { found: vec![], is_open: true }
    }

    pub fn one(value: Expr, environment: &Rc<Environment>) -> Self {
        Self { found: vec![Origin { value, environment: environment.clone() }], is_open: false }
    }

    pub fn is_empty(&self) -> bool {
        self.found.is_empty() && !self.is_open
    }

    pub fn or_open(self) -> Self {
        if self.is_empty() { Self::open() } else { self }
    }

    pub fn join(mut self, other: Self) -> Self {
        self.found.extend(other.found);
        self.is_open |= other.is_open;
        self
    }

    pub fn each(self, next: impl Fn(&Origin) -> Self) -> Self {
        let is_open = self.is_open;

        self.found.iter().map(next).fold(Self { found: vec![], is_open }, Self::join)
    }
}

pub(super) fn literal(at: &At, value: &Value) -> Expr {
    let node = match value {
        Value::Null => Node::Null,
        Value::Bool(value) => Node::Bool(*value),
        Value::String(text) => Node::String(text.clone()),
        Value::Number(number) => number.as_i64().map_or(Node::Unsupported("number"), Node::Int),
        Value::Array(items) => Node::Array(items.iter().map(|item| Some(Item { key: None, value: literal(at, item) })).collect()),
        Value::Object(fields) => {
            let item = |(key, value): (&String, &Value)| Some(Item { key: Some(text(at, key)), value: literal(at, value) });
            Node::Array(fields.iter().map(item).collect())
        }
    };

    Expr { at: at.clone(), node }
}

pub(super) fn text(at: &At, text: &str) -> Expr {
    Expr { at: at.clone(), node: Node::String(text.into()) }
}

impl<'t, 'a> Search<'t, 'a> {
    pub fn new(types: &'t Types<'a>) -> Self {
        Self { types, active: RefCell::default() }
    }

    pub fn once(&self, key: String, find: impl FnOnce() -> Origins) -> Origins {
        if !self.active.borrow_mut().insert(key.clone()) {
            return Origins::default();
        }
        let found = find();
        self.active.borrow_mut().remove(&key);

        found
    }

    pub fn of(&self, expression: &Expr, environment: &Rc<Environment>) -> Origins {
        let of = |part: &Expr| self.of(part, environment);
        match &expression.node {
            Node::Variable(name) if name != "this" => self.variable(name, environment),
            Node::Property { owner, name, .. } => self.property(owner, name, environment),
            Node::ClassConstant { class, name } if name != "class" => self.constant(expression, class, name, environment),
            Node::Index { array, key: Some(key) } => self.item(of(array), self.key(key, environment).as_deref()),
            Node::Ternary { then, otherwise, .. } | Node::Binary(Operator::Coalesce, then, otherwise) => of(then).join(of(otherwise)),
            Node::Match { arms, default, .. } => {
                let bodies = arms.iter().map(|arm| &arm.body).chain(default.as_deref());
                bodies.map(of).fold(Origins::default(), Origins::join)
            }
            Node::Assign(_, value) | Node::YieldFrom(value) | Node::Cast(_, value) => of(value),
            Node::Throw(_) => Origins::default(),
            Node::Method { owner, name, arguments } => self.returned(self.class_of(owner, environment), name, arguments, environment, expression),
            Node::StaticMethod { class, name, arguments } if class == PRELUDE => self.library(name, arguments, environment),
            Node::StaticMethod { class, name, arguments } => {
                self.returned(self.types.static_class(class, environment).ok(), name, arguments, environment, expression)
            }
            Node::Function { name, fallback, arguments } => self.library(fallback.as_deref().unwrap_or(name), arguments, environment),
            _ => Origins::one(expression.clone(), environment),
        }
    }

    pub fn class_of(&self, object: &Expr, environment: &Rc<Environment>) -> Option<String> {
        match &object.node {
            Node::Variable(name) if name == "this" => Some(environment.class.clone()),
            _ => self.types.of(object, environment).ok()?.class,
        }
    }

    pub fn key(&self, key: &Expr, environment: &Rc<Environment>) -> Option<String> {
        match self.types.project.evaluate(key, environment.constant_scope(key)).ok()? {
            Value::String(key) => Some(key),
            Value::Number(key) => Some(key.to_string()),
            _ => None,
        }
    }

    pub fn item(&self, arrays: Origins, key: Option<&str>) -> Origins {
        arrays.each(|Origin { value, environment }| match &value.node {
            Node::Array(items) => self.items(items, key, environment),
            Node::Null => Origins::default(),
            _ => Origins::open(),
        })
    }

    fn items(&self, items: &[Option<Item>], key: Option<&str>, environment: &Rc<Environment>) -> Origins {
        let mut result = Origins::default();
        for (position, item) in items.iter().enumerate() {
            let Some(item) = item else { continue };
            if let Node::Unpack(list) = &item.value.node {
                result = result.join(self.item(self.of(list, environment), None));
                continue;
            }
            let own = match &item.key {
                None => Some(position.to_string()),
                Some(key) => self.key(key, environment),
            };
            if key.is_none() || own.is_none() || own.as_deref() == key {
                result = result.join(self.of(&item.value, environment));
            }
        }

        result
    }

    pub fn keys(&self, arrays: Origins) -> Origins {
        arrays.each(|Origin { value, environment }| {
            let Node::Array(items) = &value.node else { return Origins::open() };
            let mut result = Origins::default();
            for (position, item) in items.iter().enumerate() {
                result = result.join(match item.as_ref().map(|item| &item.key) {
                    Some(Some(key)) => self.of(key, environment),
                    _ => Origins::one(Expr { at: value.at.clone(), node: Node::Int(position as i64) }, environment),
                });
            }
            result
        })
    }

    fn library(&self, name: &str, arguments: &[Argument], environment: &Rc<Environment>) -> Origins {
        let name = name.to_ascii_lowercase();
        let first = || arguments.first().map_or_else(Origins::open, |array| self.of(&array.value, environment));
        match name.as_str() {
            "array_merge" => arguments.iter().map(|array| self.of(&array.value, environment)).fold(Origins::default(), Origins::join),
            "array_keys" => self.keyed(self.keys(first())),
            name if SAME_ELEMENTS.contains(&name) => first(),
            name if ONE_ELEMENT.contains(&name) => self.item(first(), None),
            _ => Origins::open(),
        }
    }

    fn keyed(&self, keys: Origins) -> Origins {
        keys.each(|Origin { value, environment }| {
            let item = Item { key: None, value: value.clone() };
            Origins::one(Expr { at: value.at.clone(), node: Node::Array(vec![Some(item)]) }, environment)
        })
    }

    fn constant(&self, expression: &Expr, class: &str, name: &str, environment: &Rc<Environment>) -> Origins {
        let project = self.types.project;
        let Ok(class) = self.types.static_class(class, environment) else { return Origins::open() };
        let lineage = project.lineage(&class).unwrap_or_default();
        let found = lineage.iter().find_map(|class| Some((class, class.constants.iter().find(|constant| constant.name == name)?)));
        match found {
            Some((owner, constant)) if constant.is_case => {
                let node = Node::ClassConstant { class: owner.name.clone(), name: name.into() };
                Origins::one(Expr { at: expression.at.clone(), node }, environment)
            }
            Some((owner, constant)) => match &constant.value {
                Some(value) => self.once(format!("constant {}::{name}", owner.name), || self.of(value, &self.in_class(&owner.name, environment))),
                None => Origins::open(),
            },
            None => Origins::open(),
        }
    }

    pub fn in_class(&self, class: &str, environment: &Rc<Environment>) -> Rc<Environment> {
        Environment::new(class, class.into(), environment.function.clone(), std::collections::HashMap::new(), None)
    }

    fn returned(&self, class: Option<String>, name: &str, arguments: &[Argument], environment: &Rc<Environment>, call: &Expr) -> Origins {
        let Some(class) = class else { return Origins::open() };
        let project = self.types.project;
        if let Ok(cases) = project.cases(&class)
            && !cases.is_empty()
            && matches!(name.to_ascii_lowercase().as_str(), "cases" | "from" | "tryfrom")
        {
            return self.cases(&call.at, &class, &cases, name.eq_ignore_ascii_case("cases"), environment);
        }
        let method = project.method(&class, name).ok().flatten().filter(|method| project.is_own(&class) && !method.is_abstract);
        let Some(method) = method else { return Origins::one(call.clone(), environment) };
        let Ok(called) = self.types.call(&class, &method, arguments, environment) else { return Origins::open() };

        self.once(format!("result {:p}", Rc::as_ptr(&method)), || self.results(&method.body, &called).or_open())
    }

    fn results(&self, body: &[Statement], environment: &Rc<Environment>) -> Origins {
        let results = statements(body).into_iter().filter_map(|statement| match &statement.kind {
            crate::ast::Kind::Return(Some(value)) => Some(value),
            _ => None,
        });

        results.map(|value| self.of(value, environment)).fold(Origins::default(), Origins::join)
    }

    fn cases(&self, at: &At, class: &str, cases: &[Value], lists: bool, environment: &Rc<Environment>) -> Origins {
        let case =
            |case: &Value| Expr { at: at.clone(), node: Node::ClassConstant { class: class.into(), name: case["name"].as_str().unwrap_or_default().into() } };
        if lists {
            let items = cases.iter().map(|value| Some(Item { key: None, value: case(value) })).collect();
            return Origins::one(Expr { at: at.clone(), node: Node::Array(items) }, environment);
        }

        cases.iter().map(|value| Origins::one(case(value), environment)).fold(Origins::default(), Origins::join)
    }
}
