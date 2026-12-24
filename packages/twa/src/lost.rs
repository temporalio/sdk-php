use crate::ast::{Expr, Function, Kind, Node, Shape, Statement};
use crate::error::Result;
use crate::lint::Finding;
use crate::project::Project;
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::rc::Rc;

const LOST: &str = "This write erases the data of a signal or an update that arrived before the wait.";
const WORKFLOW: &str = "Temporal\\Workflow";
const WAITS: [&str; 2] = ["await", "awaitWithTimeout"];

#[derive(Clone, Default)]
struct State {
    unseen: HashSet<String>,
    assigned: HashSet<String>,
    erased: HashMap<String, Rc<Expr>>,
}

#[derive(Default)]
struct Loop {
    exits: Vec<State>,
    rounds: Vec<State>,
}

#[derive(Default)]
struct Access {
    reads: HashSet<String>,
    writes: HashSet<String>,
}

struct Search<'a> {
    project: &'a Project,
    class: &'a str,
    written: HashSet<String>,
    guards: HashSet<String>,
    active: Vec<String>,
    loops: Vec<Loop>,
    returns: Vec<Vec<State>>,
    found: Vec<Finding>,
}

pub fn lost_messages(project: &Project, directory: &Path, class: &str) -> Result<Vec<Finding>> {
    let workflow = project.workflow(class)?;
    let mut handlers = Access::default();
    for (_, handler) in workflow.signals.iter().chain(&workflow.updates) {
        if let Some(method) = project.method(class, handler)? {
            accesses(project, class, &method, &mut HashSet::new(), &mut handlers)?;
        }
    }
    let guards = handlers.reads.difference(&handlers.writes).cloned().collect();
    let mut search = Search { project, class, written: handlers.writes, guards, active: vec![], loops: vec![], returns: vec![], found: vec![] };
    if let Some(method) = project.method(class, &workflow.handler)?.filter(|_| !search.written.is_empty()) {
        search.call(&method, State::default())?;
    }

    for finding in &mut search.found {
        let source = std::fs::read(directory.join(&finding.file))?;
        let line = source[..finding.start as usize].rsplit(|&byte| byte == b'\n').next().unwrap_or_default();
        finding.column = line.len() as u32 + 1;
    }

    Ok(search.found)
}

fn own_property(expression: &Expr) -> Option<&str> {
    match &expression.node {
        Node::Property { owner, name, .. } if is_this(owner) => Some(name),
        Node::Index { array, .. } => own_property(array),
        _ => None,
    }
}

fn is_this(expression: &Expr) -> bool {
    matches!(&expression.node, Node::Variable(name) if name == "this")
}

fn own_method(node: &Node) -> Option<&str> {
    match node {
        Node::Method { owner, name, .. } if is_this(owner) => Some(name),
        Node::StaticMethod { class, name, .. } if matches!(class.as_str(), "self" | "static") => Some(name),
        _ => None,
    }
}

fn accesses(project: &Project, class: &str, function: &Function, seen: &mut HashSet<String>, found: &mut Access) -> Result<()> {
    let mut nested: Vec<Rc<Function>> = vec![];
    let mut called = vec![];
    for statement in &function.body {
        statement.walk(&mut |statement| {
            for expression in statement.expressions() {
                expression.walk(&mut |expression| {
                    match &expression.node {
                        Node::Assign(target, _) | Node::Compound(_, target, _) | Node::Increment { target, .. } => {
                            found.writes.extend(own_property(target).map(String::from));
                        }
                        Node::Property { owner, name, .. } if is_this(owner) => {
                            found.reads.insert(name.clone());
                        }
                        Node::Closure(inner) => nested.push(inner.clone()),
                        _ => {}
                    }
                    called.extend(own_method(&expression.node).map(String::from));
                });
            }
        });
    }
    for inner in nested {
        accesses(project, class, &inner, seen, found)?;
    }
    for name in called {
        if seen.insert(name.to_ascii_lowercase())
            && let Some(method) = project.method(class, &name)?
        {
            accesses(project, class, &method, seen, found)?;
        }
    }

    Ok(())
}

fn is_empty_value(expression: &Expr) -> bool {
    match &expression.node {
        Node::Null | Node::Bool(_) | Node::Int(_) | Node::String(_) | Node::ClassConstant { .. } => true,
        Node::Array(items) => items.is_empty(),
        _ => false,
    }
}

fn joined(states: impl IntoIterator<Item = State>) -> Option<State> {
    states.into_iter().reduce(|mut first, other| {
        first.unseen.extend(other.unseen);
        first.assigned.extend(other.assigned);
        first.erased.extend(other.erased);
        first
    })
}

impl Search<'_> {
    fn call(&mut self, function: &Function, state: State) -> Result<State> {
        if self.active.iter().any(|active| active.eq_ignore_ascii_case(&function.name)) {
            return Ok(self.suspended());
        }
        self.active.push(function.name.clone());
        self.returns.push(vec![]);
        let loops = std::mem::take(&mut self.loops);
        let end = self.statements(&function.body, state)?;
        self.loops = loops;
        self.active.pop();
        let returns = self.returns.pop().unwrap_or_default();

        Ok(joined(returns.into_iter().chain(end)).unwrap_or_default())
    }

    fn suspended(&self) -> State {
        State { unseen: self.written.clone(), ..State::default() }
    }

    fn statements(&mut self, body: &[Statement], state: State) -> Result<Option<State>> {
        let mut state = state;
        for statement in body {
            match self.statement(statement, state)? {
                Some(next) => state = next,
                None => return Ok(None),
            }
        }

        Ok(Some(state))
    }

    fn statement(&mut self, statement: &Statement, mut state: State) -> Result<Option<State>> {
        match &statement.kind {
            Kind::Expression(expression) => {
                self.expression(expression, &mut state)?;
                Ok((!matches!(expression.node, Node::Throw(_))).then_some(state))
            }
            Kind::Return(value) => {
                if let Some(value) = value {
                    self.expression(value, &mut state)?;
                }
                if let Some(returns) = self.returns.last_mut() {
                    returns.push(state);
                }
                Ok(None)
            }
            Kind::If { clauses, otherwise } => {
                let mut ends = vec![];
                for (condition, body) in clauses {
                    self.expression(condition, &mut state)?;
                    ends.extend(self.statements(body, state.clone())?);
                }
                ends.extend(self.statements(otherwise, state)?);
                Ok(joined(ends))
            }
            Kind::For { init, conditions, advance, body } => {
                self.expressions(init, &mut state)?;
                let is_endless = conditions.iter().all(|condition| matches!(condition.node, Node::Bool(true)));
                self.repeat(
                    state,
                    |search, state| {
                        search.expressions(conditions, state)?;
                        Ok((!is_endless).then(|| state.clone()))
                    },
                    body,
                    advance,
                )
            }
            Kind::Foreach { array, body, .. } => {
                self.expression(array, &mut state)?;
                self.repeat(state, |_, state| Ok(Some(state.clone())), body, &[])
            }
            Kind::DoWhile { body, condition } => {
                let is_first = Cell::new(true);
                self.repeat(state, |_, state| Ok((!is_first.replace(false)).then(|| state.clone())), body, std::slice::from_ref(condition))
            }
            Kind::Break(levels) | Kind::Continue(levels) => {
                let index = self.loops.len().checked_sub(*levels);
                if let Some(level) = index.and_then(|index| self.loops.get_mut(index)) {
                    if matches!(statement.kind, Kind::Break(_)) { &mut level.exits } else { &mut level.rounds }.push(state);
                }
                Ok(None)
            }
            Kind::Switch { subject, cases } => {
                self.expression(subject, &mut state)?;
                self.loops.push(Loop::default());
                let mut falling = None;
                for case in cases {
                    if let Some(condition) = &case.condition {
                        self.expression(condition, &mut state)?;
                    }
                    let entry = joined(falling.into_iter().chain([state.clone()])).unwrap_or_default();
                    falling = self.statements(&case.body, entry)?;
                }
                let level = self.loops.pop().unwrap_or_default();
                Ok(joined(level.exits.into_iter().chain(level.rounds).chain(falling).chain([state])))
            }
            Kind::Try { body, catches, finally } => {
                let end = self.statements(body, state.clone())?;
                let caught = joined(end.clone().into_iter().chain([state])).unwrap_or_default();
                let mut ends: Vec<State> = end.into_iter().collect();
                for catch in catches {
                    ends.extend(self.statements(&catch.body, caught.clone())?);
                }
                match (joined(ends), finally) {
                    (Some(state), Some(finally)) => self.statements(finally, state),
                    (state, _) => Ok(state),
                }
            }
            Kind::Block(body) => self.statements(body, state),
            Kind::Unset(values) => {
                self.expressions(values, &mut state)?;
                Ok(Some(state))
            }
            _ => Ok(Some(state)),
        }
    }

    fn repeat(
        &mut self,
        state: State,
        enter: impl Fn(&mut Self, &mut State) -> Result<Option<State>>,
        body: &[Statement],
        advance: &[Expr],
    ) -> Result<Option<State>> {
        let mut head = Some(state);
        let mut exits = vec![];
        for _ in 0..2 {
            let Some(mut state) = head.take() else { break };
            exits.extend(enter(self, &mut state)?);
            self.loops.push(Loop::default());
            let end = self.statements(body, state)?;
            let level = self.loops.pop().unwrap_or_default();
            exits.extend(level.exits);
            if let Some(mut next) = joined(end.into_iter().chain(level.rounds)) {
                self.expressions(advance, &mut next)?;
                head = Some(next);
            }
        }
        if let Some(mut state) = head {
            exits.extend(enter(self, &mut state)?);
        }

        Ok(joined(exits))
    }

    fn expressions(&mut self, expressions: &[Expr], state: &mut State) -> Result<()> {
        expressions.iter().try_for_each(|expression| self.expression(expression, state))
    }

    fn expression(&mut self, expression: &Expr, state: &mut State) -> Result<()> {
        match &expression.node {
            Node::Assign(target, value) => {
                self.expression(value, state)?;
                match own_property(target) {
                    Some(name) if matches!(target.node, Node::Property { .. }) => {
                        state.assigned.insert(name.into());
                        let unseen = state.unseen.remove(name);
                        if is_empty_value(value) && unseen {
                            state.erased.insert(name.into(), Rc::new(expression.clone()));
                        }
                    }
                    _ => self.expression(target, state)?,
                }
            }
            Node::Property { owner, name, .. } if is_this(owner) => {
                state.unseen.remove(name);
            }
            Node::Yield(Some(inner)) | Node::YieldFrom(inner) => {
                if let Some(method) = own_method(&inner.node).map(|name| self.project.method(self.class, name)).transpose()?.flatten()
                    && method.is_generator()
                {
                    for argument in inner.children() {
                        self.child(argument, state)?;
                    }
                    *state = self.call(&method, std::mem::take(state))?;
                    return Ok(());
                }
                self.expression(inner, state)?;
                let mut seen = Access::default();
                let mut conditions = vec![];
                inner.walk(&mut |expression| {
                    if let Node::StaticMethod { class, name, arguments } = &expression.node
                        && class == WORKFLOW
                        && WAITS.iter().any(|wait| wait.eq_ignore_ascii_case(name))
                    {
                        conditions.extend(arguments.iter().filter_map(|argument| match &argument.value.node {
                            Node::Closure(condition) => Some(condition.clone()),
                            _ => None,
                        }));
                    }
                });
                for condition in conditions {
                    accesses(self.project, self.class, &condition, &mut HashSet::new(), &mut seen)?;
                }
                self.report(state, &seen.reads);
                *state = self.suspended();
                state.unseen.retain(|name| !seen.reads.contains(name));
            }
            Node::Closure(function) if function.shape != Shape::Arrow => {}
            _ => {
                for child in expression.children() {
                    self.child(child, state)?;
                }
                if let Some(method) = own_method(&expression.node).map(|name| self.project.method(self.class, name)).transpose()?.flatten()
                    && !method.is_generator()
                {
                    *state = self.call(&method, std::mem::take(state))?;
                }
            }
        }

        Ok(())
    }

    fn child(&mut self, expression: &Expr, state: &mut State) -> Result<()> {
        if is_this(expression) { Ok(()) } else { self.expression(expression, state) }
    }

    fn report(&mut self, state: &State, awaited: &HashSet<String>) {
        if !state.assigned.is_disjoint(&self.guards) {
            return;
        }
        for (name, write) in &state.erased {
            if !awaited.contains(name) || self.found.iter().any(|finding| finding.line == write.at.line && finding.file == *write.at.file) {
                continue;
            }
            self.found.push(Finding {
                construct: format!("$this->{name} before the wait"),
                reason: LOST.into(),
                file: write.at.file.to_string(),
                line: write.at.line,
                column: 0,
                start: write.at.span.start,
                end: write.at.span.end,
                chain: self.active.iter().map(|method| format!("{}::{method}", self.class)).collect(),
            });
        }
    }
}
