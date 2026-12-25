use crate::ast::{Argument, Expr, Function, Kind, Node, Statement};
use crate::error::Result;
use crate::lint::Finding;
use crate::lint::lost_message::{Access, WORKFLOW, accesses, is_empty_value, is_this, own_method};
use crate::project::Project;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

const NOT_CARRIED: &str = "The run changes this value and gives it to operations. The arguments of continue-as-new do not contain it, so the next run starts again with the first value.";
const CONTINUE: &str = "continueAsNew";
const CONTINUE_STUB: &str = "newContinueAsNewStub";
const NO_OPERATIONS: [&str; 3] = ["timer", "await", "awaitWithTimeout"];
const OPERATION_PREFIXES: [&str; 2] = ["new", "execute"];

#[derive(Clone, Default)]
pub(crate) struct State {
    changed: HashSet<String>,
    kept: HashSet<String>,
}

pub(crate) struct Carried<'a> {
    project: &'a Project,
    class: &'a str,
    sources: HashMap<String, HashSet<String>>,
    replaced: HashSet<String>,
    limits: HashSet<String>,
    from_messages: HashSet<String>,
    repeated: HashSet<String>,
    dropped: Vec<(String, Rc<Expr>, Vec<String>)>,
}

impl State {
    pub(crate) fn join(&mut self, other: Self) {
        self.changed.extend(other.changed);
        self.kept.extend(other.kept);
    }

    pub(crate) fn next_round(&mut self) {
        self.kept.extend(self.changed.iter().cloned());
    }
}

fn is_workflow_call(node: &Node, method: &str) -> bool {
    matches!(node, Node::StaticMethod { class, name, .. } if class == WORKFLOW && name.eq_ignore_ascii_case(method))
}

fn variable(function: &str, name: &str) -> String {
    format!("{}${name}", function.to_ascii_lowercase())
}

fn root(expression: &Expr, function: &str) -> Option<String> {
    match &expression.node {
        Node::Variable(name) if name != "this" => Some(variable(function, name)),
        Node::Property { owner, name, .. } if is_this(owner) => Some(format!("$this->{name}")),
        Node::Property { owner: inner, .. } | Node::Index { array: inner, .. } => root(inner, function),
        _ => None,
    }
}

fn gives_this(expression: &Expr) -> bool {
    is_this(expression) || expression.children().into_iter().any(|child| gives_this(child) && !(is_this(child) && is_member(&expression.node)))
}

fn is_member(node: &Node) -> bool {
    matches!(node, Node::Property { .. }) || own_method(node).is_some()
}

fn is_whole(expression: &Expr) -> bool {
    match &expression.node {
        Node::Variable(_) => true,
        Node::Property { owner, .. } => is_this(owner),
        _ => false,
    }
}

fn each_expression(body: &[Statement], visit: &mut dyn FnMut(&Expr)) {
    for statement in body {
        statement.walk(&mut |inner| inner.expressions().into_iter().for_each(|expression| expression.walk(visit)));
    }
}

pub(crate) fn continues(body: &[Statement]) -> bool {
    body.iter().any(|statement| statement.any(&mut |node| is_workflow_call(node, CONTINUE) || is_workflow_call(node, CONTINUE_STUB)))
}

fn leaves_a_loop(body: &[Statement]) -> bool {
    body.iter().any(|statement| match &statement.kind {
        Kind::Break(_) => true,
        Kind::Block(inner) => leaves_a_loop(inner),
        _ => false,
    })
}

impl<'a> Carried<'a> {
    pub(crate) fn new(project: &'a Project, class: &'a str, messages: &[Rc<Function>]) -> Result<Self> {
        let mut carried = Self {
            project,
            class,
            sources: HashMap::new(),
            replaced: HashSet::new(),
            limits: HashSet::new(),
            from_messages: HashSet::new(),
            repeated: HashSet::new(),
            dropped: vec![],
        };
        for method in project.methods(class)? {
            for statement in &method.body {
                carried.learn(statement, &method.name)?;
            }
        }
        for message in messages {
            let mut changed = HashSet::new();
            each_expression(&message.body, &mut |part| changed.extend(carried.growing(part, &message.name)));
            carried.from_messages.extend(changed);
        }

        Ok(carried)
    }

    fn learn(&mut self, statement: &Statement, function: &str) -> Result<()> {
        match &statement.kind {
            Kind::If { clauses, .. } => {
                for (condition, _) in clauses.iter().filter(|(_, body)| continues(body) || leaves_a_loop(body)) {
                    self.limit(condition, function)?;
                }
            }
            Kind::For { conditions, .. } => conditions.iter().try_for_each(|condition| self.limit(condition, function))?,
            Kind::DoWhile { condition, .. } => self.limit(condition, function)?,
            Kind::Foreach { array, key, value, .. } => {
                let given = self.reads(array, function)?;
                for target in key.iter().chain([&**value]) {
                    self.replaced.extend(root(target, function));
                    self.give(root(target, function), given.clone());
                }
            }
            _ => {}
        }
        for expression in statement.expressions() {
            let mut parts = vec![];
            expression.walk(&mut |part| parts.push(part));
            for part in parts {
                self.learn_from(part, function)?;
            }
        }
        for inner in statement.bodies().into_iter().flatten() {
            self.learn(inner, function)?;
        }

        Ok(())
    }

    fn learn_from(&mut self, expression: &Expr, function: &str) -> Result<()> {
        match &expression.node {
            Node::Assign(target, value) => {
                let given = self.reads(value, function)?;
                if is_whole(target) && self.growing(expression, function).is_none() && !is_empty_value(value) {
                    self.replaced.extend(root(target, function));
                }
                self.give(root(target, function), given);
            }
            Node::Compound(_, target, value) => {
                let given = self.reads(value, function)?;
                self.give(root(target, function), given);
            }
            Node::Method { arguments, .. } | Node::StaticMethod { arguments, .. } => {
                let Some(method) = own_method(&expression.node).map(|name| self.project.method(self.class, name)).transpose()?.flatten() else {
                    return Ok(());
                };
                for (index, argument) in arguments.iter().enumerate() {
                    let named = argument.name.as_ref().and_then(|name| method.parameters.iter().find(|parameter| parameter.name == *name));
                    if let Some(parameter) = named.or_else(|| method.parameters.get(index)) {
                        let given = self.reads(&argument.value, function)?;
                        self.give(Some(variable(&method.name, &parameter.name)), given);
                    }
                }
            }
            _ => {}
        }

        Ok(())
    }

    fn give(&mut self, target: Option<String>, given: HashSet<String>) {
        if let Some(target) = target {
            self.sources.entry(target).or_default().extend(given);
        }
    }

    fn limit(&mut self, condition: &Expr, function: &str) -> Result<()> {
        let limits = self.reads(condition, function)?;
        self.limits.extend(limits);

        Ok(())
    }

    fn reads(&self, expression: &Expr, function: &str) -> Result<HashSet<String>> {
        let mut found = HashSet::new();
        let mut called = vec![];
        expression.walk(&mut |part| {
            found.extend(root(part, function));
            called.extend(own_method(&part.node));
        });
        for name in called {
            if let Some(method) = self.project.method(self.class, name)? {
                let mut access = Access::default();
                accesses(self.project, self.class, &method, &mut HashSet::new(), &mut access)?;
                found.extend(access.reads.iter().map(|name| format!("$this->{name}")));
            }
        }

        Ok(found)
    }

    fn origins(&self, expressions: &[&Expr], function: &str) -> Result<HashSet<String>> {
        let mut found = HashSet::new();
        let mut pending: Vec<String> = vec![];
        for expression in expressions {
            pending.extend(self.reads(expression, function)?);
        }
        while let Some(next) = pending.pop() {
            pending.extend(self.sources.get(&next).into_iter().flatten().filter(|source| !found.contains(*source)).cloned());
            found.insert(next);
        }

        Ok(found)
    }

    fn growing(&self, expression: &Expr, function: &str) -> Option<String> {
        match &expression.node {
            Node::Compound(_, target, _) | Node::Increment { target, .. } => root(target, function),
            Node::Assign(target, _) if matches!(target.node, Node::Index { .. }) => root(target, function),
            Node::Assign(target, value) if is_whole(target) => {
                let changed = root(target, function)?;
                let mut is_own = false;
                if let Node::Binary(_, left, right) = &value.node {
                    is_own = [left, right].into_iter().any(|side| root(side, function).as_ref() == Some(&changed));
                }
                is_own.then_some(changed)
            }
            _ => None,
        }
    }

    pub(crate) fn after_wait(&self, mut state: State) -> State {
        state.changed.extend(self.from_messages.iter().cloned());

        state
    }

    pub(crate) fn test(&self, condition: &Expr, state: &mut State, function: &str) -> Result<()> {
        for known in self.reads(condition, function)?.intersection(&self.from_messages) {
            state.changed.remove(known);
        }

        Ok(())
    }

    pub(crate) fn start(&mut self, operation: &Expr, state: &State, function: &str) -> Result<()> {
        let mut arguments: Vec<&Expr> = vec![];
        operation.walk(&mut |part| match &part.node {
            Node::Method { owner, arguments: given, .. } if !is_this(owner) => arguments.extend(given.iter().map(|argument| &argument.value)),
            Node::StaticMethod { class, name, arguments: given }
                if class == WORKFLOW && NO_OPERATIONS.iter().all(|other| !other.eq_ignore_ascii_case(name)) =>
            {
                arguments.extend(given.iter().map(|argument| &argument.value));
            }
            _ => {}
        });
        if arguments.is_empty() || operation.any(&mut |node| is_workflow_call(node, CONTINUE)) {
            return Ok(());
        }
        let used = self.origins(&arguments, function)?;
        self.repeated.extend(used.intersection(&state.kept).cloned());

        Ok(())
    }

    pub(crate) fn follow(&mut self, expression: &Expr, state: &mut State, active: &[String]) -> Result<()> {
        let function = active.last().map(String::as_str).unwrap_or_default();
        if let Some(changed) = self.growing(expression, function) {
            state.changed.insert(changed);
            return Ok(());
        }
        match &expression.node {
            Node::Assign(target, _) if is_whole(target) => {
                if let Some(target) = root(target, function) {
                    state.changed.remove(&target);
                    state.kept.remove(&target);
                }
            }
            Node::StaticMethod { class, name, arguments } if class == WORKFLOW => {
                if name.eq_ignore_ascii_case(CONTINUE) {
                    if self.is_same_type(arguments)? {
                        self.close(expression, &arguments[1..], state, active)?;
                    }
                } else if OPERATION_PREFIXES.iter().any(|prefix| name.starts_with(prefix)) {
                    self.start(expression, state, function)?;
                }
            }
            Node::Method { owner, arguments, .. } => {
                if let Some(stub) = self.stub(owner, function)
                    && self.is_same_type(&stub)?
                {
                    self.close(expression, arguments, state, active)?;
                }
            }
            _ => {}
        }

        Ok(())
    }

    fn stub(&self, owner: &Expr, function: &str) -> Option<Vec<Argument>> {
        if let Node::StaticMethod { arguments, .. } = &owner.node {
            return is_workflow_call(&owner.node, CONTINUE_STUB).then(|| arguments.clone());
        }
        let stub = root(owner, function)?;
        let mut found = None;
        for method in self.project.methods(self.class).ok()? {
            each_expression(&method.body, &mut |part| {
                if let Node::Assign(target, value) = &part.node
                    && root(target, &method.name).as_ref() == Some(&stub)
                    && let Node::StaticMethod { arguments, .. } = &value.node
                    && is_workflow_call(&value.node, CONTINUE_STUB)
                {
                    found = Some(arguments.clone());
                }
            });
        }

        found
    }

    fn is_same_type(&self, arguments: &[Argument]) -> Result<bool> {
        let Some(name) = arguments.first().and_then(|argument| self.project.text(&argument.value, self.class).ok()) else {
            return Ok(false);
        };
        let own = self.project.workflow(self.class)?.name;

        Ok(name == own || self.project.workflow(&name).is_ok_and(|workflow| workflow.name == own))
    }

    fn close(&mut self, expression: &Expr, arguments: &[Argument], state: &State, active: &[String]) -> Result<()> {
        let arguments: Vec<&Expr> = arguments.iter().map(|argument| &argument.value).collect();
        if arguments.iter().any(|argument| gives_this(argument)) {
            return Ok(());
        }
        let passed = self.origins(&arguments, active.last().map(String::as_str).unwrap_or_default())?;
        let place = Rc::new(expression.clone());
        for name in state.changed.iter().filter(|name| !passed.contains(*name) && !self.replaced.contains(*name) && !self.limits.contains(*name)) {
            self.dropped.push((name.clone(), place.clone(), active.to_vec()));
        }

        Ok(())
    }

    pub(crate) fn findings(self) -> Vec<Finding> {
        let mut found: Vec<Finding> = vec![];
        for (name, place, active) in self.dropped.into_iter().filter(|(name, ..)| self.repeated.contains(name)) {
            let shown = &name[name.find('$').unwrap_or_default()..];
            let construct = format!("{shown} at continue-as-new");
            if found.iter().any(|finding| finding.construct == construct && finding.line == place.at.line) {
                continue;
            }
            found.push(Finding {
                construct,
                reason: NOT_CARRIED.into(),
                file: place.at.file.to_string(),
                line: place.at.line,
                column: 0,
                start: place.at.span.start,
                end: place.at.span.end,
                chain: active.iter().map(|method| format!("{}::{method}", self.class)).collect(),
            });
        }
        found.sort_by(|left, right| (left.line, &left.construct).cmp(&(right.line, &right.construct)));

        found
    }
}
