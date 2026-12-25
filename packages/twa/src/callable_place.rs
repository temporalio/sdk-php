use crate::ast::{Argument, Class, ClassKind, Expr, Kind, Node, Operator, Statement};
use crate::library::{LIBRARY, callback_position};
use crate::types::WORKFLOW;
use std::collections::HashMap;

pub const OWN: &str = "this->";

#[derive(Clone, Copy, PartialEq)]
pub enum Caller {
    OwnClass,
    OtherClass,
}

#[derive(Default)]
struct Place {
    reads: usize,
    known_reads: usize,
    callers: Vec<Caller>,
    copies: Vec<String>,
}

#[derive(Default)]
pub struct Places(HashMap<String, Place>);

impl Places {
    pub fn of(body: &[Statement]) -> Self {
        let mut places = Self::default();
        places.read(body);

        places
    }

    fn read(&mut self, body: &[Statement]) {
        for statement in body {
            statement.walk(&mut |statement| {
                if let Kind::Foreach { key, value, .. } = &statement.kind {
                    key.iter().chain([&**value]).for_each(|target| target.walk(&mut |part| self.visit(part)));
                }
                for expression in statement.expressions() {
                    expression.walk(&mut |part| self.visit(part));
                }
            });
        }
    }

    fn visit(&mut self, part: &Expr) {
        if let Node::Property { name, .. } = &part.node {
            self.place(format!("{OWN}{name}")).reads += 1;
        }
        match &part.node {
            Node::Variable(name) => self.place(name.clone()).reads += 1,
            Node::Closure(function) => {
                function.uses.iter().filter(|item| item.by_reference).for_each(|item| self.place(item.name.clone()).reads += 1);
                self.read(&function.body);
            }
            Node::Assign(target, value) => {
                self.know(target);
                if let Some(target) = name(target) {
                    for leaf in leaves(value) {
                        if let Some(leaf) = self.know(leaf) {
                            self.place(leaf).copies.push(target.clone());
                        }
                    }
                }
            }
            Node::Binary(Operator::Identical | Operator::NotIdentical, tested, other) if matches!(other.node, Node::Null) => {
                self.know(tested);
            }
            node => {
                for (callback, caller) in callbacks(node) {
                    if let Some(callback) = self.know(callback) {
                        self.place(callback).callers.push(caller);
                    }
                }
            }
        }
    }

    fn place(&mut self, name: String) -> &mut Place {
        self.0.entry(name).or_default()
    }

    fn know(&mut self, expression: &Expr) -> Option<String> {
        let name = name(expression)?;
        self.place(name.clone()).known_reads += 1;

        Some(name)
    }

    pub fn names(&self) -> impl Iterator<Item = &String> {
        self.0.keys()
    }
}

pub struct ClassPlaces {
    methods: Vec<Places>,
    private: Vec<String>,
}

impl ClassPlaces {
    pub fn of(class: &Class, uses_traits: bool) -> Self {
        let is_closed = class.kind == ClassKind::Class && !uses_traits;
        let private = class.properties.iter().filter(|property| is_closed && property.is_private && !property.is_hooked);

        Self {
            methods: class.methods.iter().map(|method| Places::of(&method.body)).collect(),
            private: private.map(|property| format!("{OWN}{}", property.name)).collect(),
        }
    }

    pub fn known(callers: &HashMap<String, Caller>) -> Self {
        let place = |caller: &Caller| Place { callers: vec![*caller], ..Place::default() };
        let methods = vec![Places(callers.iter().map(|(name, caller)| (name.clone(), place(caller))).collect())];

        Self { methods, private: callers.keys().cloned().collect() }
    }

    pub fn callers(&self) -> HashMap<String, Caller> {
        self.private.iter().filter_map(|name| Some((name.clone(), only_caller(name, &Places::default(), self)?))).collect()
    }
}

pub fn only_caller(name: &str, body: &Places, class: &ClassPlaces) -> Option<Caller> {
    let mut reached = vec![(name, body)];
    let mut callers = vec![];
    let mut index = 0;
    while let Some(&(name, body)) = reached.get(index) {
        if name.starts_with(OWN) && !class.private.iter().any(|private| private == name) {
            return None;
        }
        let bodies = if name.starts_with(OWN) { &class.methods[..] } else { std::slice::from_ref(body) };
        for body in bodies {
            let Some(place) = body.0.get(name) else { continue };
            if place.reads != place.known_reads {
                return None;
            }
            callers.extend(&place.callers);
            for copy in &place.copies {
                if !reached.iter().any(|(name, other)| name == copy && (name.starts_with(OWN) || std::ptr::eq(*other, body))) {
                    reached.push((copy, body));
                }
            }
        }
        index += 1;
    }

    if callers.contains(&Caller::OtherClass) { Some(Caller::OtherClass) } else { callers.first().copied() }
}

pub fn name(expression: &Expr) -> Option<String> {
    match &expression.node {
        Node::Variable(name) => Some(name.clone()),
        Node::Property { owner, name, .. } if matches!(&owner.node, Node::Variable(this) if this == "this") => Some(format!("{OWN}{name}")),
        _ => None,
    }
}

fn leaves(value: &Expr) -> Vec<&Expr> {
    match &value.node {
        Node::Binary(Operator::Coalesce, given, otherwise) => [leaves(given), leaves(otherwise)].concat(),
        _ => vec![value],
    }
}

fn callbacks(node: &Node) -> Vec<(&Expr, Caller)> {
    let all = |arguments: &'_ [Argument]| -> Vec<usize> { (0..arguments.len()).collect() };
    let (arguments, positions, caller) = match node {
        Node::Invoke { callee, .. } => return vec![(callee, Caller::OwnClass)],
        Node::StaticMethod { class, name, arguments } if class == LIBRARY => (arguments, vec![callback_position(name)], Caller::OwnClass),
        Node::StaticMethod { class, name, arguments } if class == WORKFLOW => match name.as_str() {
            "async" | "asyncDetached" | "sideEffect" => (arguments, vec![0], Caller::OtherClass),
            "runLocked" => (arguments, vec![1], Caller::OtherClass),
            "await" => (arguments, all(arguments), Caller::OtherClass),
            "awaitWithTimeout" => (arguments, all(arguments)[1.min(arguments.len())..].to_vec(), Caller::OtherClass),
            _ => return vec![],
        },
        Node::Method { name, arguments, .. } if matches!(name.as_str(), "then" | "catch" | "otherwise" | "finally" | "always" | "addCompensation") => {
            (arguments, all(arguments), Caller::OtherClass)
        }
        _ => return vec![],
    };

    positions.into_iter().filter_map(|position| arguments.get(position)).map(|argument| (&argument.value, caller)).collect()
}
