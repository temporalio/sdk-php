use super::magic::{OFFSET_EXISTS, OFFSET_GET, OFFSET_SET, OFFSET_UNSET};
use super::steps::{EXISTS_READ_AND_WRITE, READ_AND_WRITE, Step, WRITE};
use crate::php::body::Body;
use crate::php::targets::targets;
use mago_span::HasSpan;
use mago_syntax::cst::{Assignment, AssignmentOperator, Expression};

impl<'arena> Body<'_, 'arena> {
    pub(super) fn offset(&mut self, node: &impl HasSpan, container: &'arena Expression<'arena>) {
        for step in self.uses.take(node, container) {
            let magic = match step {
                Step::Exists => OFFSET_EXISTS,
                Step::Read => OFFSET_GET,
                Step::Write => OFFSET_SET,
                Step::Remove => OFFSET_UNSET,
            };
            self.call_magic(container, magic);
        }
    }

    pub(super) fn assignment(&mut self, assignment: &'arena Assignment<'arena>) {
        let Assignment { lhs, rhs, .. } = assignment;
        match assignment.operator {
            AssignmentOperator::Assign(_) => {
                self.write(lhs);
                if matches!(
                    lhs.unparenthesized(),
                    Expression::Array(_) | Expression::List(_)
                ) {
                    self.call_magic(rhs, OFFSET_GET);
                }
            }
            AssignmentOperator::Coalesce(_) => self.uses.add(lhs, EXISTS_READ_AND_WRITE),
            AssignmentOperator::Concat(_) => {
                self.uses.add(lhs, READ_AND_WRITE);
                self.make_texts([*lhs, *rhs]);
            }
            _ => self.uses.add(lhs, READ_AND_WRITE),
        }
    }

    pub(super) fn write(&mut self, target: &Expression) {
        for target in targets(target) {
            self.uses.add(target, WRITE);
        }
    }
}
