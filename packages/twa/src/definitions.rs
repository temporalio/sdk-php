use crate::ast::{Argument, Expr, Function, Kind as StatementKind, Node, Shape, Statement};
use crate::php::facts;
use crate::types::{Environment, Kind, TIME_CLASSES, Types, VALUES, expressions, statements};
use sha2::{Digest, Sha256};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt::Write;
use std::rc::Rc;

const CONSTRUCTOR: &str = "__construct";

pub struct Definitions<'t, 'a> {
    types: &'t Types<'a>,
    callers: &'t BTreeSet<String>,
    is_shared: bool,
    text: String,
    seen: HashSet<String>,
    called: HashSet<*const Function>,
}

struct Definition<'e> {
    start: u32,
    text: String,
    reads: Vec<&'e Expr>,
}

struct Header<'e> {
    text: String,
    reads: Vec<&'e Expr>,
}

#[derive(Clone, Copy)]
enum Place<'n> {
    Variable(&'n str),
    Property(&'n str),
    Call(&'n str),
}

impl Place<'_> {
    fn is_base_of(self, expression: &Expr) -> bool {
        match (self, &expression.node) {
            (Self::Variable(name), Node::Variable(other)) | (Self::Property(name), Node::Property { name: other, .. }) if name == other => true,
            (_, Node::Index { array: inner, .. } | Node::Property { owner: inner, .. }) => self.is_base_of(inner),
            (_, Node::Array(items)) => items.iter().flatten().any(|item| self.is_base_of(&item.value)),
            _ => false,
        }
    }
}

pub fn digest(types: &Types, expressions: &[Expr], environment: &Rc<Environment>, callers: &BTreeSet<String>) -> Option<String> {
    let mut definitions = Definitions::new(types, callers);
    for expression in expressions {
        definitions.write(&expression.node);
        definitions.follow(expression, environment);
    }

    definitions.is_shared.then(|| Sha256::digest(definitions.text).iter().map(|byte| format!("{byte:02x}")).collect())
}

pub fn place(types: &Types, expression: &Expr, environment: &Rc<Environment>) -> usize {
    let start = expression.at.span.start;
    match &expression.node {
        Node::Variable(name) => Definitions::new(types, &BTreeSet::new()).earlier(name, start, environment),
        _ => start as usize,
    }
}

impl<'t, 'a> Definitions<'t, 'a> {
    fn new(types: &'t Types<'a>, callers: &'t BTreeSet<String>) -> Self {
        Self { types, callers, is_shared: true, text: String::new(), seen: HashSet::new(), called: HashSet::new() }
    }

    fn earlier(&self, name: &str, start: u32, environment: &Rc<Environment>) -> usize {
        let definitions = self.definitions(&environment.function.body, Place::Variable(name), environment);

        definitions.iter().filter(|definition| definition.start < start).count()
    }
}

impl Definitions<'_, '_> {
    fn write(&mut self, value: &dyn std::fmt::Debug) {
        let _ = writeln!(self.text, "{value:?}");
    }

    fn follow(&mut self, expression: &Expr, environment: &Rc<Environment>) {
        let mut parts = vec![];
        expression.walk(&mut |part| parts.push(part));
        for part in parts {
            if let Ok(stub) = self.types.of(part, environment)
                && stub.is(&[Kind::Activity, Kind::Child, Kind::Nexus])
            {
                self.write(&(&stub.class, &stub.options.workflow));
                continue;
            }
            match &part.node {
                Node::Variable(name) if name != "this" => self.variable(name, part.at.span.start, environment),
                Node::Property { owner, name, .. } => self.property(owner, name, part.at.span.start, environment),
                Node::ClassConstant { class, name } => self.constant(&environment.class, &environment.scope, class, name),
                Node::StaticVariable(_) => self.is_shared = false,
                Node::StaticProperty { class, name } => {
                    self.is_shared &= matches!(self.types.shared_property(&part.at, class, name, environment), Ok(None));
                    self.static_property(class, name, environment);
                }
                Node::Closure(function) => self.body(function, &environment.child(function)),
                _ => {}
            }
            if matches!(
                part.node,
                Node::Yield(_) | Node::YieldFrom(_) | Node::Method { .. } | Node::StaticMethod { .. } | Node::Function { .. } | Node::Invoke { .. }
            ) {
                self.order(part, &environment.function);
            }
            self.method(part, environment);
        }
    }

    fn body(&mut self, function: &Function, environment: &Rc<Environment>) {
        for statement in statements(&function.body) {
            for expression in statement.expressions() {
                self.follow(expression, environment);
            }
        }
    }

    fn order(&mut self, call: &Expr, function: &Function) {
        let text = format!("{:?}", call.node);
        let earlier = statements(&function.body)
            .into_iter()
            .flat_map(expressions)
            .filter(|other| other.at.span.start < call.at.span.start && std::mem::discriminant(&other.node) == std::mem::discriminant(&call.node))
            .filter(|other| format!("{:?}", other.node) == text)
            .count();
        self.write(&earlier);
    }

    fn variable(&mut self, name: &str, start: u32, environment: &Rc<Environment>) {
        let function = &environment.function;
        let position = function.parameters.iter().position(|parameter| parameter.name == name);
        if let Some(parent) = &environment.parent
            && position.is_none()
            && (function.shape == Shape::Arrow || function.uses.iter().any(|item| item.name == name))
        {
            self.variable(name, function.at.span.start, parent);
        }
        let definitions = self.definitions(&function.body, Place::Variable(name), environment);
        let earlier = definitions.iter().filter(|definition| definition.start < start).count();
        self.write(&(name, earlier));
        if !self.seen.insert(format!("{:p} {name} {earlier}", Rc::as_ptr(function))) {
            return;
        }
        self.emit(definitions, environment);
        if let Some(position) = position {
            self.write(&(&function.name, position, &function.parameters[position].default));
            if !self.called.contains(&Rc::as_ptr(function)) {
                self.callers(environment);
            }
        }
    }

    fn callers(&mut self, environment: &Rc<Environment>) {
        let function = &environment.function;
        if !self.seen.insert(format!("callers of {:p} in {}", Rc::as_ptr(function), environment.class)) {
            return;
        }
        if let Some(parent) = &environment.parent {
            self.write(&parent.function.body);
            self.body(&parent.function, parent);
            return;
        }
        for caller in self.methods(&[&environment.class]) {
            let definitions = self.definitions(&caller.function.body, Place::Call(&function.name), &caller);
            if !definitions.is_empty() {
                self.write(&caller.function.name);
                self.emit(definitions, &caller);
            }
        }
    }

    fn property(&mut self, owner: &Expr, name: &str, start: u32, environment: &Rc<Environment>) {
        let class = self.class_of(owner, environment).unwrap_or_default();
        let mut entries = vec![];
        let methods = self.methods(&[&class, &environment.class]);
        for method in &methods {
            let definitions = self.definitions(&method.function.body, Place::Property(name), method);
            let is_here = Rc::ptr_eq(&method.function, &environment.function);
            let earlier = definitions.iter().filter(|definition| is_here && definition.start < start).count();
            if !definitions.is_empty() {
                entries.push((method, earlier, definitions));
            }
        }
        let earlier: Vec<usize> = entries.iter().map(|(_, earlier, _)| *earlier).collect();
        self.write(&(name, &earlier));
        if !self.seen.insert(format!("{class}->{name} {earlier:?}")) {
            return;
        }
        let project = self.types.project;
        if let Ok(Some(property)) = project.property(&class, name) {
            self.write(&property.default);
        }
        if let Ok(Some(constructor)) = project.method(&class, CONSTRUCTOR)
            && let Some(position) = constructor.parameters.iter().position(|parameter| parameter.promoted && parameter.name == name)
        {
            self.write(&(position, &constructor.parameters[position].default));
            self.callers(&environment_of(&class, constructor));
        }
        for (method, _, definitions) in entries {
            self.write(&method.function.name);
            self.emit(definitions, method);
        }
    }

    fn constant(&mut self, class: &str, scope: &str, owner: &str, name: &str) {
        let project = self.types.project;
        let owner = match owner {
            "self" => scope.to_string(),
            "static" => class.to_string(),
            "parent" => project.parent(scope).unwrap_or_default(),
            other => other.to_string(),
        };
        let lineage = project.lineage(&owner).unwrap_or_default();
        let found = lineage.iter().find_map(|class| Some((class, class.constants.iter().find(|constant| constant.name == name)?)));
        let Some((declaring, value)) = found.and_then(|(declaring, constant)| Some((declaring, constant.value.as_ref()?))) else {
            return;
        };
        self.value(value, &declaring.name, &format!("{}::{name}", declaring.name));
    }

    fn static_property(&mut self, class: &str, name: &str, environment: &Rc<Environment>) {
        let lineage = self.types.static_class(class, environment).and_then(|class| self.types.project.lineage(&class)).unwrap_or_default();
        let found = lineage.iter().find_map(|class| Some((class, class.properties.iter().find(|property| property.is_static && property.name == name)?)));
        if let Some((declaring, value)) = found.and_then(|(declaring, property)| Some((declaring, property.default.as_ref()?))) {
            self.value(value, &declaring.name, &format!("{}::${name}", declaring.name));
        }
    }

    fn value(&mut self, value: &Expr, declaring: &str, place: &str) {
        if let Ok(value) = self.types.project.evaluate(value, declaring) {
            self.write(&value);
            return;
        }
        self.write(&value.node);
        if !self.seen.insert(place.into()) {
            return;
        }
        let mut constants = vec![];
        value.walk(&mut |part| {
            if let Node::ClassConstant { class, name } = &part.node {
                constants.push((class, name));
            }
        });
        for (class, name) in constants {
            self.constant(declaring, declaring, class, name);
        }
    }

    fn method(&mut self, call: &Expr, environment: &Rc<Environment>) {
        let (class, name, arguments) = match &call.node {
            Node::Method { owner, name, arguments } => (self.class_of(owner, environment), name.as_str(), &arguments[..]),
            Node::MethodReference { owner, name } => (self.class_of(owner, environment), name.as_str(), &[][..]),
            Node::StaticMethod { class, name, arguments } => (self.types.static_class(class, environment).ok(), name.as_str(), &arguments[..]),
            Node::New { class, arguments } => (self.types.static_class(class, environment).ok(), CONSTRUCTOR, &arguments[..]),
            Node::Invoke { callee, arguments } => (self.class_of(callee, environment), "__invoke", &arguments[..]),
            _ => return,
        };
        let project = self.types.project;
        let Some(class) = class.filter(|class| project.is_own(class)) else { return };
        let hidden = project.private_method(&environment.scope, &class, name).unwrap_or_default();
        let Some(method) = hidden.or_else(|| project.method(&class, name).unwrap_or_default()) else { return };
        self.called.insert(Rc::as_ptr(&method));
        if self.seen.insert(format!("{class} {}::{name}", method.scope)) {
            self.write(&method);
            let environment = self.types.call(&class, &method, arguments, environment).unwrap_or_else(|_| environment_of(&class, method.clone()));
            self.body(&method, &environment);
        }
    }

    fn emit(&mut self, definitions: Vec<Definition>, environment: &Rc<Environment>) {
        for definition in definitions {
            self.write(&definition.text);
            for read in definition.reads {
                self.follow(read, environment);
            }
        }
    }

    fn methods(&self, classes: &[&str]) -> Vec<Rc<Environment>> {
        let mut result: Vec<Rc<Environment>> = vec![];
        for class in classes.iter().copied().chain(self.callers.iter().map(String::as_str)) {
            for method in self.types.project.methods(class).unwrap_or_default() {
                if self.types.project.is_own(class) && !result.iter().any(|known| Rc::ptr_eq(&known.function, &method)) {
                    result.push(Environment::new(class, method.scope.clone(), method, HashMap::new(), None));
                }
            }
        }
        result.sort_by(|left, right| left.function.name.cmp(&right.function.name));

        result
    }

    fn definitions<'e>(&self, body: &'e [Statement], place: Place, environment: &Rc<Environment>) -> Vec<Definition<'e>> {
        let mut result = vec![];
        self.collect(body, place, environment, &mut vec![], &mut result);

        result
    }

    fn collect<'e>(&self, body: &'e [Statement], place: Place, environment: &Rc<Environment>, headers: &mut Vec<Header<'e>>, result: &mut Vec<Definition<'e>>) {
        for statement in body {
            let start = statement.at.span.start;
            let reads = statement.expressions();
            let mut define = |start: u32, text: String, reads: Vec<&'e Expr>| {
                let path: Vec<&String> = headers.iter().map(|header| &header.text).collect();
                let reads = headers.iter().flat_map(|header| header.reads.iter().copied()).chain(reads).collect();
                result.push(Definition { start, text: format!("{path:?} {text}"), reads });
            };
            match &statement.kind {
                StatementKind::Foreach { array, key, value, .. } if key.iter().chain([&**value]).any(|target| place.is_base_of(target)) => {
                    define(start, format!("{key:?} {value:?} {array:?}"), vec![array]);
                }
                StatementKind::Unset(values) if values.iter().any(|value| place.is_base_of(value)) => define(start, format!("unset {values:?}"), reads.clone()),
                StatementKind::Try { body, catches, .. } => {
                    for catch in catches {
                        if matches!(place, Place::Variable(name) if catch.variable.as_deref() == Some(name)) {
                            let reads = statements(body).into_iter().flat_map(Statement::expressions).collect();
                            define(catch.at.span.start, format!("{:?} {body:?}", catch.classes), reads);
                        }
                    }
                }
                _ => {}
            }
            for expression in &reads {
                if self.changes(expression, place, environment) {
                    define(expression.at.span.start, format!("{expression:?}"), vec![expression]);
                }
            }
            for (index, body) in statement.bodies().into_iter().enumerate() {
                headers.push(Header { text: format!("{index} {:?} {reads:?}", std::mem::discriminant(&statement.kind)), reads: reads.clone() });
                self.collect(body, place, environment, headers, result);
                headers.pop();
            }
        }
    }

    fn changes(&self, expression: &Expr, place: Place, environment: &Rc<Environment>) -> bool {
        let is_passed =
            |arguments: &[Argument]| arguments.iter().any(|argument| place.is_base_of(&argument.value) && self.can_change(&argument.value, None, environment));
        let mut parts = vec![];
        expression.walk(&mut |part| parts.push(part));

        parts.into_iter().any(|part| match &part.node {
            Node::Assign(target, _) | Node::Compound(_, target, _) | Node::Increment { target, .. } => place.is_base_of(target),
            Node::Closure(function) if !matches!(place, Place::Variable(name) if !function.refers(name)) => {
                let environment = environment.child(function);
                !self.definitions(&function.body, place, &environment).is_empty()
            }
            Node::Function { name, fallback, arguments } => {
                let name = fallback.as_deref().unwrap_or(name);
                arguments.iter().enumerate().any(|(position, argument)| facts(name).writes(position) && place.is_base_of(&argument.value))
            }
            Node::Method { name, .. } | Node::StaticMethod { name, .. } | Node::MethodReference { name, .. }
                if matches!(place, Place::Call(called) if called.eq_ignore_ascii_case(name)) =>
            {
                true
            }
            Node::New { .. } => matches!(place, Place::Call(CONSTRUCTOR)),
            Node::StaticMethod { class, arguments, .. } => {
                self.types.static_class(class, environment).is_ok_and(|class| self.types.project.is_own(&class)) && is_passed(arguments)
            }
            Node::Method { owner, name, arguments } => {
                place.is_base_of(owner) && self.can_change(owner, Some(name), environment) || is_passed(arguments) && self.can_change(owner, None, environment)
            }
            _ => false,
        })
    }

    fn can_change(&self, object: &Expr, method: Option<&str>, environment: &Rc<Environment>) -> bool {
        let Ok(kind) = self.types.of(object, environment) else { return true };
        let Some(class) = kind.class.filter(|_| kind.kind == Kind::Object || kind.kind == Kind::Opaque) else {
            return false;
        };
        let is_object = !TIME_CLASSES.contains(&class.as_str()) && !VALUES.contains(&class.as_str());

        is_object && !method.is_some_and(|method| self.types.is_passive_in(&[class], method).unwrap_or(false))
    }

    fn class_of(&self, object: &Expr, environment: &Rc<Environment>) -> Option<String> {
        match &object.node {
            Node::Variable(name) if name == "this" => Some(environment.class.clone()),
            _ => self.types.of(object, environment).ok()?.class,
        }
    }
}

fn environment_of(class: &str, method: Rc<Function>) -> Rc<Environment> {
    Environment::new(class, class.to_string(), method, HashMap::new(), None)
}
