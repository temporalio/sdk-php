use super::assign::base;
use super::{CONSTRUCTOR, Compiler, unsupported};
use crate::ast::{At, Expr, Function, Kind as StatementKind, Node, Operator, Statement};
use crate::error::Result;
use crate::routine::{Frame, Link};
use crate::tla;
use std::rc::Rc;

impl<'a> Compiler<'a> {
    pub(super) fn may_be_uninitialized(&self, expression: &Expr, frame: &Rc<Frame>) -> Result<bool> {
        let Node::Property { owner, name, .. } = &expression.node else {
            return Ok(false);
        };
        match self.types.of(owner, &frame.environment)?.class {
            Some(class) => Ok(self.uninitialized(&class, name, frame)?.is_some()),
            None => Ok(false),
        }
    }

    pub(super) fn check_quiet_element(&self, expression: &Expr, frame: &Rc<Frame>) -> Result<()> {
        if self.may_be_uninitialized(base(expression), frame)? {
            return unsupported(&expression.at, "element of a typed property without a default value in isset(), empty() or ??");
        }

        Ok(())
    }

    pub(super) fn uninitialized(&self, class: &str, name: &str, frame: &Rc<Frame>) -> Result<Option<String>> {
        let Some(property) = self.project.properties(class)?.into_iter().find(|property| property.name == name) else {
            return Ok(None);
        };
        if property.hint.is_none() || property.default.is_some() {
            return Ok(None);
        }
        let is_this = |target: &Expr| matches!(&target.node, Node::Property { owner, name: field, .. } if field == name && matches!(&owner.node, Node::Variable(this) if this == "this"));
        let is_assigned =
            |statement: &Statement| matches!(&statement.kind, StatementKind::Expression(Expr { node: Node::Assign(target, _), .. }) if is_this(target));
        let assigns = self.project.method(class, CONSTRUCTOR)?.is_some_and(|constructor| {
            constructor.parameters.iter().any(|parameter| parameter.promoted && parameter.name == name)
                || constructor
                    .body
                    .iter()
                    .take_while(|statement| !matches!(statement.kind, StatementKind::Return(_)))
                    .position(is_assigned)
                    .is_some_and(|position| !self.may_miss_a_write(class, &constructor.body[..=position], frame))
        });
        let mut current = Some(frame);
        while let Some(caller) = current {
            if caller.environment.function.name == CONSTRUCTOR {
                return Ok(Some(property.scope));
            }
            current = caller.parent.as_ref();
        }

        Ok((!assigns).then_some(property.scope))
    }

    pub(super) fn check_initialized(&mut self, id: String, declaring: &str, name: &str, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let field = tla::identifier(name);
        let message = format!("Typed property {declaring}::${name} must not be accessed before initialization");

        self.check_value(&id, |compiler, id| format!("{id} /= Null /\\ {}.heap[{id}.object].{field} = Uninitialized", compiler.state()), &message, frame, at)
    }

    pub(crate) fn check_value(&mut self, value: &str, fails: impl Fn(&Self, &str) -> String, message: &str, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let place = self.slot(frame, "owner");
        self.store(&place, value, at)?;
        let (failed, read) = (self.next(frame, at), self.next(frame, at));
        let test = fails(self, &self.load(&place));
        self.branch(&test, &failed, &read, &failed, at)?;
        self.raise("Error", tla::string(message), frame, at)?;
        self.jump(&read, &read, at)?;

        Ok(self.load(&place))
    }

    pub(super) fn check_condition_reads(&mut self, function: &Rc<Function>, frame: &Rc<Frame>, at: &At) -> Result<()> {
        let [Statement { kind: StatementKind::Return(Some(returned)), .. }] = function.body.as_slice() else {
            return Ok(());
        };
        let mut reads = vec![];
        first_reads(returned, &mut reads);
        let class = frame.environment.class.clone();
        for name in reads {
            if self.is_unset(&class, name)? || self.is_assigned_before(function, name, frame) {
                continue;
            }
            if let Some(declaring) = self.uninitialized(&class, name, frame)? {
                let this = self.object(&Expr { at: at.clone(), node: Node::Variable("this".into()) }, frame)?;
                self.check_initialized(this, &declaring, name, frame, at)?;
            }
        }

        Ok(())
    }

    pub(super) fn is_initialized_in_condition(&self, owner: &Expr, name: &str, frame: &Rc<Frame>) -> Result<bool> {
        let Some(routine) = frame.parent.as_ref().filter(|_| frame.link == Link::Condition) else {
            return Ok(false);
        };
        if !matches!(&owner.node, Node::Variable(this) if this == "this") || self.is_unset(&frame.environment.class, name)? {
            return Ok(false);
        }
        let condition = &frame.environment.function;
        let mut reads = vec![];
        if let [Statement { kind: StatementKind::Return(Some(returned)), .. }] = condition.body.as_slice()
            && self.checked_conditions.contains(&Rc::as_ptr(condition))
        {
            first_reads(returned, &mut reads);
        }

        Ok(reads.contains(&name) || self.is_assigned_before(condition, name, routine))
    }

    fn is_unset(&self, class: &str, name: &str) -> Result<bool> {
        let is_this = |target: &Expr| matches!(&target.node, Node::Property { owner, name: field, .. } if field == name && matches!(&owner.node, Node::Variable(this) if this == "this"));
        let mut unsets = false;
        for method in self.project.methods(class)? {
            for statement in &method.body {
                statement.walk(&mut |inner| unsets |= matches!(&inner.kind, StatementKind::Unset(values) if values.iter().any(is_this)));
            }
        }

        Ok(unsets)
    }

    fn is_assigned_before(&self, condition: &Rc<Function>, name: &str, routine: &Rc<Frame>) -> bool {
        let is_this = |target: &Expr| matches!(&target.node, Node::Property { owner, name: field, .. } if field == name && matches!(&owner.node, Node::Variable(this) if this == "this"));
        let is_assigned =
            |statement: &Statement| matches!(&statement.kind, StatementKind::Expression(Expr { node: Node::Assign(target, _), .. }) if is_this(target));

        assigned_before(&routine.environment.function.body, condition, &is_assigned, false) == Some(true)
    }
}

fn first_reads<'e>(expression: &'e Expr, reads: &mut Vec<&'e str>) {
    match &expression.node {
        Node::Property { owner, name, nullsafe: false } if matches!(&owner.node, Node::Variable(this) if this == "this") => reads.push(name),
        Node::Property { owner, nullsafe: false, .. } | Node::Not(owner) => first_reads(owner, reads),
        Node::Binary(operator, left, right) if !matches!(operator, Operator::And | Operator::Or | Operator::Coalesce) => {
            first_reads(left, reads);
            first_reads(right, reads);
        }
        _ => {}
    }
}

fn assigned_before(body: &[Statement], condition: &Rc<Function>, is_assigned: &dyn Fn(&Statement) -> bool, before: bool) -> Option<bool> {
    let mut assigned = before;
    for statement in body {
        if statement.any(&mut |node| matches!(node, Node::Closure(function) if Rc::ptr_eq(function, condition))) {
            return statement.bodies().into_iter().find_map(|inner| assigned_before(inner, condition, is_assigned, assigned)).or(Some(assigned));
        }
        assigned |= is_assigned(statement);
    }

    None
}

pub(super) fn is_this(expression: &Expr) -> bool {
    matches!(&expression.node, Node::Variable(name) if name == "this")
}
