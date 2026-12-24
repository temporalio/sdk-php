use super::expression::{Argument, Expr, Node, Part};
use super::function::Function;
use super::statement::{Kind, Statement};

impl Function {
    pub fn refers(&self, name: &str) -> bool {
        self.uses.iter().any(|item| item.name == name && item.by_reference)
    }

    pub fn shared(&self) -> Vec<&str> {
        let mut names = vec![];
        for statement in &self.body {
            statement.walk(&mut |statement| {
                for expression in statement.expressions() {
                    expression.walk(&mut |part| {
                        if let Node::Closure(inner) = &part.node {
                            names.extend(inner.uses.iter().filter(|item| item.by_reference).map(|item| item.name.as_str()));
                        }
                    });
                }
            });
        }
        names.sort_unstable();
        names.dedup();

        names
    }

    pub fn is_generator(&self) -> bool {
        self.body.iter().any(|statement| statement.any(&mut |node| matches!(node, Node::Yield(_) | Node::YieldFrom(_))))
    }
}

impl Expr {
    pub fn children(&self) -> Vec<&Expr> {
        fn values(arguments: &[Argument]) -> Vec<&Expr> {
            arguments.iter().map(|argument| &argument.value).collect()
        }

        match &self.node {
            Node::Interpolated(parts) => parts
                .iter()
                .filter_map(|part| match part {
                    Part::Value(value) => Some(value),
                    Part::Text(_) => None,
                })
                .collect(),
            Node::Array(items) => items.iter().flatten().flat_map(|item| item.key.iter().chain(std::iter::once(&item.value))).collect(),
            Node::Assign(left, right) | Node::Compound(_, left, right) | Node::Binary(_, left, right) => vec![left, right],
            Node::Index { array, key } => std::iter::once(&**array).chain(key.as_deref()).collect(),
            Node::Yield(value) => value.iter().map(|value| &**value).collect(),
            Node::ClassOf(value)
            | Node::Clone(value)
            | Node::YieldFrom(value)
            | Node::Negate(value)
            | Node::Not(value)
            | Node::Cast(_, value)
            | Node::Empty(value)
            | Node::InstanceOf(value, _)
            | Node::Throw(value)
            | Node::Increment { target: value, .. }
            | Node::Property { owner: value, .. }
            | Node::Unpack(value)
            | Node::Reference { variable: value, .. }
            | Node::MethodReference { owner: value, .. } => vec![value],
            Node::Isset(items) => items.iter().collect(),
            Node::Ternary { condition, then, otherwise } => vec![condition, then, otherwise],
            Node::Match { subject, arms, default } => std::iter::once(&**subject)
                .chain(arms.iter().flat_map(|arm| arm.conditions.iter().chain(std::iter::once(&arm.body))))
                .chain(default.as_deref())
                .collect(),
            Node::New { arguments, .. } | Node::StaticMethod { arguments, .. } | Node::Function { arguments, .. } => values(arguments),
            Node::Method { owner: first, arguments, .. } | Node::Invoke { callee: first, arguments } => {
                std::iter::once(&**first).chain(values(arguments)).collect()
            }
            Node::Null
            | Node::Bool(_)
            | Node::Int(_)
            | Node::Float(_)
            | Node::String(_)
            | Node::ClassConstant { .. }
            | Node::Variable(_)
            | Node::StaticProperty { .. }
            | Node::StaticVariable(_)
            | Node::Closure(_)
            | Node::Unknown(_)
            | Node::Exit
            | Node::Unsupported(_) => vec![],
        }
    }

    pub fn any(&self, filter: &mut dyn FnMut(&Node) -> bool) -> bool {
        filter(&self.node) || self.children().into_iter().any(|child| child.any(filter))
    }

    pub fn walk<'a>(&'a self, visit: &mut dyn FnMut(&'a Expr)) {
        visit(self);
        for child in self.children() {
            child.walk(visit);
        }
    }
}

impl Statement {
    pub fn expressions(&self) -> Vec<&Expr> {
        match &self.kind {
            Kind::Expression(value) => vec![value],
            Kind::Return(value) => value.iter().collect(),
            Kind::If { clauses, .. } => clauses.iter().map(|(condition, _)| condition).collect(),
            Kind::For { init, conditions, advance, .. } => init.iter().chain(conditions).chain(advance).collect(),
            Kind::Foreach { array, .. } => vec![array],
            Kind::DoWhile { condition, .. } => vec![condition],
            Kind::Switch { subject, cases } => std::iter::once(subject).chain(cases.iter().filter_map(|case| case.condition.as_ref())).collect(),
            Kind::Unset(values) => values.iter().collect(),
            _ => vec![],
        }
    }

    pub fn bodies(&self) -> Vec<&[Statement]> {
        match &self.kind {
            Kind::If { clauses, otherwise } => clauses.iter().map(|(_, body)| &body[..]).chain(std::iter::once(&otherwise[..])).collect(),
            Kind::For { body, .. } | Kind::Foreach { body, .. } | Kind::DoWhile { body, .. } | Kind::Block(body) => vec![body],
            Kind::Try { body, catches, finally } => {
                std::iter::once(&body[..]).chain(catches.iter().map(|catch| &catch.body[..])).chain(finally.iter().map(|finally| &finally[..])).collect()
            }
            Kind::Switch { cases, .. } => cases.iter().map(|case| &case.body[..]).collect(),
            _ => vec![],
        }
    }

    pub fn any(&self, filter: &mut dyn FnMut(&Node) -> bool) -> bool {
        self.expressions().into_iter().any(|expression| expression.any(filter))
            || self.bodies().into_iter().any(|body| body.iter().any(|statement| statement.any(filter)))
    }

    pub fn walk<'a>(&'a self, visit: &mut dyn FnMut(&'a Statement)) {
        visit(self);
        for body in self.bodies() {
            for statement in body {
                statement.walk(visit);
            }
        }
    }
}
