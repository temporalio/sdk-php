use super::body::Body;
use super::owner::Owner;
use super::targets::targets;
use crate::graph::FunctionId;
use foldhash::HashMap;
use mago_span::{HasSpan, Span};
use mago_syntax::cst::{
    Closure, DirectVariable, Expression, Foreach, ForeachTarget, Node, Static,
    StaticPropertyAccess, Variable,
};
use mago_word::{Word, word};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum State {
    Property { class: Word, name: Word },
    Variable { function: FunctionId, name: Word },
}

pub struct Access {
    pub caller: FunctionId,
    pub line: u32,
    pub state: State,
    pub is_read: bool,
    pub is_written: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Use {
    Name,
    Read,
    Write,
    ReadAndWrite,
}

#[derive(Default)]
pub struct Accesses {
    uses: HashMap<Span, Use>,
    pub found: Vec<Access>,
}

impl<'arena> Body<'_, 'arena> {
    pub(super) fn static_access(&mut self, node: Node<'arena, 'arena>) {
        match node {
            Node::Assignment(assignment) if assignment.operator.is_assign() => {
                self.changes(assignment.lhs, Use::Write);
            }
            Node::Assignment(assignment) => self.changes(assignment.lhs, Use::ReadAndWrite),
            Node::UnaryPrefix(unary)
                if unary.operator.is_increment_or_decrement() || unary.operator.is_reference() =>
            {
                self.changes(unary.operand, Use::ReadAndWrite);
            }
            Node::UnaryPostfix(unary) => self.changes(unary.operand, Use::ReadAndWrite),
            Node::Unset(unset) => {
                let values = unset.values.iter();
                values.for_each(|value| self.changes(value, Use::Write));
            }
            Node::Foreach(foreach) => self.changes_of_foreach(foreach),
            Node::Closure(closure) => self.captures(closure),
            Node::Static(variables) => self.static_variables(variables),
            Node::StaticPropertyAccess(access) => self.static_property(access),
            Node::DirectVariable(variable) => self.static_variable(variable),
            _ => {}
        }
    }

    fn changes(&mut self, target: &'arena Expression<'arena>, how: Use) {
        for target in targets(target) {
            self.accesses.uses.insert(changed(target).span(), how);
        }
    }

    fn changes_of_foreach(&mut self, foreach: &'arena Foreach<'arena>) {
        let value = match &foreach.target {
            ForeachTarget::Value(target) => target.value,
            ForeachTarget::KeyValue(target) => {
                self.changes(target.key, Use::Write);
                target.value
            }
        };
        self.changes(value, Use::Write);
        if let Expression::UnaryPrefix(unary) = value
            && unary.operator.is_reference()
        {
            self.changes(foreach.expression, Use::ReadAndWrite);
        }
    }

    fn captures(&mut self, closure: &'arena Closure<'arena>) {
        let clauses = closure.use_clause.iter();
        for used in clauses.flat_map(|clause| clause.variables.iter()) {
            if used.ampersand.is_some() {
                let span = used.variable.span();
                self.accesses.uses.insert(span, Use::ReadAndWrite);
            }
            self.static_variable(&used.variable);
        }
    }

    fn static_variables(&mut self, variables: &'arena Static<'arena>) {
        let function = self.classes.functions.row(self.scope().function);
        let is_a_closure = function.container.is_some();
        for item in variables.items.iter() {
            let variable = item.variable();
            self.accesses.uses.insert(variable.span(), Use::Name);
            if !is_a_closure {
                self.scope_mut().declare_static(variable.name);
            }
        }
    }

    fn static_variable(&mut self, variable: &DirectVariable) {
        let how = self.use_of(variable);
        let Some(function) = self.scope().function_of_static(variable.name) else {
            return;
        };
        let name = word(variable.name);
        let state = State::Variable { function, name };
        self.access(variable, function, state, how);
    }

    fn static_property(&mut self, access: &'arena StaticPropertyAccess<'arena>) {
        let how = self.use_of(access);
        let Variable::Direct(property) = &access.property else {
            return;
        };
        self.accesses.uses.insert(property.span(), Use::Name);
        let has_a_name = matches!(
            access.class,
            Expression::Identifier(_)
                | Expression::Self_(_)
                | Expression::Static(_)
                | Expression::Parent(_)
        );
        if has_a_name {
            let name = word(property.name);
            for owner in self.owners(access.class).into_iter().flatten() {
                if let Some(class) = self.declaring_class(&owner, name) {
                    let caller = self.scope().function;
                    self.access(access, caller, State::Property { class, name }, how);
                }
            }
        }
    }

    fn declaring_class(&self, owner: &Owner, property: Word) -> Option<Word> {
        let (Owner::Exactly(class) | Owner::AnyOf(class)) = owner;
        let class = class.declaring_property_ids.get(&property)?;
        let class = self.classes.codebase.class_likes.get(class)?;
        class.flags.is_user_defined().then_some(class.name)
    }

    fn use_of(&mut self, node: &impl HasSpan) -> Use {
        self.accesses.uses.remove(&node.span()).unwrap_or(Use::Read)
    }

    fn access(&mut self, at: &impl HasSpan, caller: FunctionId, state: State, how: Use) {
        let is_a_copy = caller != self.scope().function;
        let access = Access {
            caller,
            line: self.line(at.span()),
            state,
            is_read: matches!(how, Use::Read | Use::ReadAndWrite),
            is_written: matches!(how, Use::Write | Use::ReadAndWrite) && !is_a_copy,
        };
        self.accesses.found.push(access);
    }
}

fn changed<'a, 'arena>(target: &'a Expression<'arena>) -> &'a Expression<'arena> {
    match target.unparenthesized() {
        Expression::ArrayAccess(access) => changed(access.array),
        Expression::ArrayAppend(append) => changed(append.array),
        target => target,
    }
}
