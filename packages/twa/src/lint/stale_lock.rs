use super::Finding;
use super::lost_message::{Access as Accesses, WORKFLOW, accesses, own_method};
use crate::ast::{Argument, Expr, Function, Kind, Node, Operator, Statement};
use crate::error::Result;
use crate::project::Project;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

const STALE: &str = "The code reads the data before it gets the lock, and the locked code changes the data. A different call can change the data between.";

type Paths = HashMap<String, String>;

#[derive(Clone, Copy, PartialEq)]
enum Access {
    Object,
    Read,
    Sent,
    Write,
}

struct Event {
    path: String,
    access: Access,
}

#[derive(Clone)]
struct Reading<'a> {
    source: &'a Expr,
    paths: HashSet<String>,
}

#[derive(Clone, Default)]
struct Known<'a> {
    paths: Paths,
    variables: HashMap<String, Reading<'a>>,
    tests: Vec<Reading<'a>>,
}

struct Search<'a> {
    project: &'a Project,
    class: &'a str,
    written: HashSet<String>,
    method: String,
    is_message: bool,
    found: Vec<Finding>,
}

pub(super) fn stale_locks(project: &Project, class: &str, handlers: &[Rc<Function>]) -> Result<Vec<Finding>> {
    let mut messages = HashSet::new();
    let mut written = Accesses::default();
    for method in handlers {
        messages.insert(method.name.to_ascii_lowercase());
        accesses(project, class, method, &mut messages, &mut written)?;
    }
    let methods = project.methods(class)?;
    let mut search = Search { project, class, written: written.writes, method: String::new(), is_message: false, found: vec![] };
    for method in &methods {
        search.is_message = messages.contains(&method.name.to_ascii_lowercase());
        search.method.clone_from(&method.name);
        search.statements(&method.body, &mut Known::default())?;
    }

    Ok(search.found)
}

fn path(expression: &Expr, paths: &Paths) -> Option<String> {
    match &expression.node {
        Node::Variable(name) if name == "this" => Some(name.clone()),
        Node::Variable(name) => paths.get(name).cloned(),
        Node::Property { owner, name, .. } => Some(format!("{}.{name}", path(owner, paths)?)),
        Node::Index { array, .. } => Some(format!("{}[]", path(array, paths)?)),
        Node::Binary(Operator::Coalesce, value, _) => path(value, paths),
        _ => None,
    }
}

fn place(path: &str) -> String {
    path.trim_end_matches("[]").into()
}

fn without_parameters(function: &Function, paths: &Paths) -> Paths {
    paths
        .iter()
        .filter(|(name, _)| !function.parameters.iter().any(|parameter| &parameter.name == *name))
        .map(|(name, path)| (name.clone(), path.clone()))
        .collect()
}

fn is_inside(path: &str, whole: &str) -> bool {
    path.strip_prefix(whole).is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', '[']))
}

fn learn_path(target: &Expr, value: Option<String>, paths: &mut Paths) {
    if let Node::Variable(name) = &target.node {
        match value {
            Some(path) => paths.insert(name.clone(), path),
            None => paths.remove(name),
        };
    }
}

fn exits(body: &[Statement]) -> bool {
    body.last().is_some_and(|last| match &last.kind {
        Kind::Return(_) => true,
        Kind::Block(body) => exits(body),
        Kind::Expression(expression) => matches!(expression.node, Node::Throw(_)),
        _ => false,
    })
}

fn closure_of(argument: &Argument) -> Option<&Rc<Function>> {
    match &argument.value.node {
        Node::Closure(function) => Some(function),
        _ => None,
    }
}

fn variables(body: &[Statement]) -> HashSet<String> {
    let mut found = HashSet::new();
    for statement in body {
        statement.walk(&mut |statement| {
            for expression in statement.expressions() {
                expression.walk(&mut |expression| match &expression.node {
                    Node::Variable(name) => {
                        found.insert(name.clone());
                    }
                    Node::Closure(function) => found.extend(variables(&function.body)),
                    _ => {}
                });
            }
        });
    }

    found
}

fn has_unlock(body: &[Statement], mutex: &str, paths: &Paths) -> bool {
    body.iter().any(|statement| {
        statement.any(
            &mut |node| matches!(node, Node::Method { owner, name, .. } if name.eq_ignore_ascii_case("unlock") && path(owner, paths).as_deref() == Some(mutex)),
        )
    })
}

impl<'a> Search<'a> {
    fn events(&self, body: &[Statement], paths: &mut Paths, active: &mut Vec<String>, events: &mut Vec<Event>) -> Result<()> {
        for statement in body {
            for expression in statement.expressions() {
                self.events_of(expression, paths, active, events)?;
            }
            if let Kind::Foreach { array, value, .. } = &statement.kind {
                learn_path(value, path(array, paths).map(|path| format!("{path}[]")), paths);
            }
            for body in statement.bodies() {
                self.events(body, paths, active, events)?;
            }
        }

        Ok(())
    }

    fn events_of(&self, expression: &Expr, paths: &mut Paths, active: &mut Vec<String>, events: &mut Vec<Event>) -> Result<()> {
        match &expression.node {
            Node::Assign(target, _) | Node::Compound(_, target, _) | Node::Increment { target, .. } => {
                if let Some(path) = path(target, paths).filter(|_| !matches!(target.node, Node::Variable(_))) {
                    events.push(Event { path: place(&path), access: Access::Write });
                }
                if let Node::Assign(_, value) | Node::Compound(_, _, value) = &expression.node {
                    self.sent(value, paths, active, events)?;
                }
                if let Node::Assign(_, value) = &expression.node {
                    let value = path(value, paths);
                    learn_path(target, value, paths);
                }
            }
            Node::Property { .. } | Node::Index { .. } if let Some(path) = path(expression, paths).filter(|path| path != "this") => {
                events.push(Event { path: place(&path), access: Access::Read })
            }
            Node::Variable(name) if let Some(path) = paths.get(name) => events.push(Event { path: place(path), access: Access::Object }),
            Node::Yield(Some(call))
                if let Node::Method { arguments, .. } | Node::StaticMethod { arguments, .. } = &call.node
                    && own_method(&call.node).is_none() =>
            {
                if let Node::Method { owner, .. } = &call.node {
                    self.events_of(owner, paths, active, events)?;
                }
                for argument in arguments {
                    self.sent(&argument.value, paths, active, events)?;
                }
            }
            Node::Closure(function) => self.events(&function.body, &mut without_parameters(function, paths), active, events)?,
            node => {
                let is_own = own_method(node).is_some();
                for child in expression.children() {
                    if !is_own || path(child, paths).is_none() {
                        self.events_of(child, paths, active, events)?;
                    }
                }
                if let Some(name) = own_method(node)
                    && !active.iter().any(|known| known.eq_ignore_ascii_case(name))
                    && let Some(method) = self.project.method(self.class, name)?
                {
                    let (Node::Method { arguments, .. } | Node::StaticMethod { arguments, .. }) = node else { return Ok(()) };
                    let passed = method.parameters.iter().zip(arguments);
                    let mut bound = passed.filter_map(|(parameter, argument)| Some((parameter.name.clone(), path(&argument.value, paths)?))).collect();
                    active.push(name.into());
                    self.events(&method.body, &mut bound, active, events)?;
                    active.pop();
                }
            }
        }

        Ok(())
    }

    fn sent(&self, value: &Expr, paths: &mut Paths, active: &mut Vec<String>, events: &mut Vec<Event>) -> Result<()> {
        match path(value, paths) {
            Some(path) => events.push(Event { path: place(&path), access: Access::Sent }),
            None => self.events_of(value, paths, active, events)?,
        }

        Ok(())
    }

    fn reading(&self, source: &'a Expr, known: &Known<'a>) -> Result<Reading<'a>> {
        let mut events = vec![];
        self.events_of(source, &mut known.paths.clone(), &mut vec![], &mut events)?;
        let changed: HashSet<_> = events.iter().filter(|event| event.access == Access::Write).map(|event| event.path.clone()).collect();
        let mut paths: HashSet<_> = events.into_iter().map(|event| event.path).filter(|path| !changed.contains(path)).collect();
        source.walk(&mut |expression| {
            if let Node::Variable(name) = &expression.node
                && let Some(reading) = known.variables.get(name)
            {
                paths.extend(reading.paths.iter().cloned());
            }
        });

        Ok(Reading { source, paths })
    }

    fn statements(&mut self, body: &'a [Statement], known: &mut Known<'a>) -> Result<()> {
        for (index, statement) in body.iter().enumerate() {
            for expression in statement.expressions() {
                self.expression(expression, &body[index + 1..], known)?;
            }
            match &statement.kind {
                Kind::Expression(call) if self.can_throw(call)? => {
                    let test = self.reading(call, known)?;
                    known.tests.push(test);
                }
                Kind::If { clauses, otherwise } => {
                    let tests = known.tests.len();
                    let mut stays = 0;
                    for (condition, body) in clauses {
                        let test = self.reading(condition, known)?;
                        known.tests.push(test);
                        self.statements(body, &mut known.clone())?;
                        stays += usize::from(exits(body) && stays == known.tests.len() - tests - 1);
                    }
                    self.statements(otherwise, &mut known.clone())?;
                    known.tests.truncate(tests + stays);
                }
                Kind::Foreach { array, value, .. } => {
                    learn_path(value, path(array, &known.paths).map(|path| format!("{path}[]")), &mut known.paths);
                    self.nested(statement, known)?;
                }
                _ => self.nested(statement, known)?,
            }
        }

        Ok(())
    }

    fn can_throw(&self, call: &Expr) -> Result<bool> {
        let method = own_method(&call.node).map(|name| self.project.method(self.class, name)).transpose()?.flatten();

        Ok(method.is_some_and(|method| method.body.iter().any(|statement| statement.any(&mut |node| matches!(node, Node::Throw(_))))))
    }

    fn nested(&mut self, statement: &'a Statement, known: &mut Known<'a>) -> Result<()> {
        statement.bodies().into_iter().try_for_each(|body| self.statements(body, known))
    }

    fn expression(&mut self, expression: &'a Expr, rest: &'a [Statement], known: &mut Known<'a>) -> Result<()> {
        match &expression.node {
            Node::StaticMethod { class, name, arguments } if class == WORKFLOW && name.eq_ignore_ascii_case("runLocked") => {
                if let Some(function) = arguments.iter().find_map(closure_of) {
                    self.locked(&function.body, known)?;
                    return self.statements(&function.body, &mut Known { paths: known.paths.clone(), ..Known::default() });
                }
            }
            Node::Method { owner, name, .. } if name.eq_ignore_ascii_case("lock") => {
                if path(owner, &known.paths).is_some_and(|mutex| has_unlock(rest, &mutex, &known.paths)) {
                    self.locked(rest, known)?;
                }
            }
            Node::Closure(function) => {
                let mut inner = Known { paths: without_parameters(function, &known.paths), ..known.clone() };
                return self.statements(&function.body, &mut inner);
            }
            _ => {}
        }
        for child in expression.children() {
            self.expression(child, rest, known)?;
        }
        if let Node::Assign(target, value) = &expression.node
            && let Node::Variable(name) = &target.node
        {
            let reading = self.reading(value, known)?;
            known.variables.insert(name.clone(), Reading { source: expression, ..reading });
            let value = path(value, &known.paths);
            learn_path(target, value, &mut known.paths);
        } else if let Node::Assign(target, _) | Node::Compound(_, target, _) | Node::Increment { target, .. } = &expression.node
            && let Some(changed) = path(target, &known.paths).map(|path| place(&path))
        {
            for reading in known.variables.values_mut().chain(&mut known.tests) {
                reading.paths.remove(&changed);
            }
        }

        Ok(())
    }

    fn locked(&mut self, body: &'a [Statement], known: &Known<'a>) -> Result<()> {
        let mut events = vec![];
        self.events(body, &mut known.paths.clone(), &mut vec![], &mut events)?;
        let is_changed = |path: &String| {
            let is_near = |event: &&Event| match event.access {
                Access::Object => event.path != *path && is_inside(path, &event.path),
                Access::Read => is_inside(path, &event.path),
                Access::Sent | Access::Write => event.path == *path,
            };
            events.iter().find(is_near).is_some_and(|event| event.access == Access::Write)
        };
        let is_stale = |reading: &Reading| reading.paths.iter().any(|path| is_changed(path) && self.is_shared(path));
        let used = variables(body);
        let values =
            known.variables.iter().filter(|(name, reading)| used.contains(*name) && is_stale(reading)).map(|(name, reading)| (format!("${name}"), reading));
        let tests = known.tests.iter().filter(|reading| is_stale(reading)).map(|reading| ("condition".to_string(), reading));
        let mut findings: Vec<_> = values.chain(tests).map(|(what, reading)| self.finding(&what, reading.source)).collect();
        findings.sort_by_key(|finding| finding.start);
        for finding in findings {
            if !self.found.iter().any(|known| known.start == finding.start && known.file == finding.file) {
                self.found.push(finding);
            }
        }

        Ok(())
    }

    fn is_shared(&self, path: &str) -> bool {
        self.is_message || path.split(['.', '[']).nth(1).is_some_and(|property| self.written.contains(property))
    }

    fn finding(&self, what: &str, source: &Expr) -> Finding {
        Finding {
            construct: format!("{what} before the lock"),
            reason: STALE.into(),
            file: source.at.file.to_string(),
            line: source.at.line,
            column: 0,
            start: source.at.span.start,
            end: source.at.span.end,
            chain: vec![format!("{}::{}", self.class, self.method)],
        }
    }
}
