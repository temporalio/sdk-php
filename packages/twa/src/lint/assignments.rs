use super::body::{Call, Callback, Found, Receiver};
use super::file::{Scan, text};
use super::replay::is_choice;
use mago_span::HasSpan;
use mago_syntax::cst;
use mago_syntax::walker::{self, Walker};

impl Scan<'_> {
    pub(super) fn assigned_value<'arena>(&self, assignment: &cst::Assignment<'arena>, found: &mut Found<'arena>) {
        let is_simple =
            matches!((assignment.lhs, &assignment.operator), (cst::Expression::Variable(cst::Variable::Direct(_)), cst::AssignmentOperator::Assign(_)));
        let is_guarded = matches!(assignment.lhs, cst::Expression::Access(cst::Access::Property(_))) && is_choice(assignment.rhs);
        if !is_simple && !is_guarded {
            self.replayed(assignment.rhs, found);
        }
        if matches!(assignment.operator, cst::AssignmentOperator::Concat(_)) {
            self.as_string(assignment.rhs, found);
        }
        if let cst::Expression::Access(cst::Access::Property(access)) = assignment.lhs
            && matches!(access.property, cst::ClassLikeMemberSelector::Identifier(_))
            && matches!(assignment.operator, cst::AssignmentOperator::Assign(_))
        {
            found.calls.push(Call::Effect);
            if let Some(is_awaited) = self.stub(assignment.rhs, found)
                && let cst::ClassLikeMemberSelector::Identifier(name) = &access.property
            {
                found.stubs.insert(text(name.value), is_awaited);
            }
            self.walk_expression(access.object, found);
            if matches!(assignment.rhs.unparenthesized(), cst::Expression::Closure(_) | cst::Expression::ArrowFunction(_))
                && matches!(self.receiver(access.object, found), Some(Receiver::This))
                && let cst::ClassLikeMemberSelector::Identifier(property) = &access.property
            {
                let mut callback = Found { values: found.values.clone(), ..Found::default() };
                self.walk_expression(assignment.rhs, &mut callback);
                found.stored.push((format!("${}()", text(property.value)), callback));
            } else {
                let previous = found.result.replace(assignment.rhs.unparenthesized().span().start.offset);
                self.walk_expression(assignment.rhs, found);
                found.result = previous;
            }
            return;
        }
        if let cst::Expression::Variable(cst::Variable::Direct(var)) = assignment.lhs
            && matches!(assignment.rhs.unparenthesized(), cst::Expression::Closure(_) | cst::Expression::ArrowFunction(_))
        {
            self.walk_in_assignment(assignment, found);
            if let cst::Expression::Closure(closure) = assignment.rhs.unparenthesized()
                && closure.use_clause.as_ref().is_some_and(|clause| clause.variables.iter().any(|item| item.ampersand.is_some()))
            {
                found.callbacks.insert(text(var.name), Callback::ByReference(assignment.rhs));
                return;
            }
            let hits = found.hits.len();
            let calls = found.calls.len();
            self.walk_expression(assignment.rhs, found);
            found.callbacks.insert(text(var.name), Callback::Bound(found.hits.split_off(hits), found.calls.split_off(calls)));
        } else {
            walker::walk_assignment(self, assignment, found);
        }
    }

    pub(super) fn assigned_variable<'arena>(&self, assignment: &cst::Assignment<'arena>, found: &mut Found<'arena>) {
        if let cst::Expression::Variable(cst::Variable::Direct(var)) = assignment.lhs {
            let name = text(var.name);
            if matches!(assignment.operator, cst::AssignmentOperator::Assign(_)) {
                found.callbacks.remove(&name);
                found.values.insert(name.clone(), assignment.rhs.unparenthesized());
            } else {
                found.values.remove(&name);
            }
            if let cst::Expression::UnaryPrefix(unary) = assignment.rhs
                && matches!(unary.operator, cst::UnaryPrefixOperator::Reference(_))
            {
                found.references.remove(&name);
                if let cst::Expression::Access(cst::Access::StaticProperty(property)) = unary.operand {
                    found.references.insert(name, self.source(property));
                }
                return;
            }
        }
        self.write(assignment.lhs, found);
    }
}
