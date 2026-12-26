use super::Reader;
use crate::flow::{Action, Check, Test, Throw, Value};
use foldhash::HashSet;
use mago_analyzer::analysis_result::AnalysisResult;
use mago_span::{HasSpan, Span};
use mago_syntax::cst::{Expression, Literal, Match, MatchArm, MatchExpressionArm};

const NOT_EXHAUSTIVE: &str = "match-not-exhaustive";
const NO_ARM: &str = "UnhandledMatchError";

pub fn incomplete_matches(result: &AnalysisResult) -> HashSet<Span> {
    let issues = result.issues.iter();
    let issues = issues.filter(|issue| issue.code.as_deref() == Some(NOT_EXHAUSTIVE));
    let subjects = issues.filter_map(|issue| issue.annotations.first());
    subjects.map(|subject| subject.span).collect()
}

pub enum Subject<'arena> {
    True,
    Value(&'arena Expression<'arena>),
}

impl<'arena> Reader<'_, '_, 'arena> {
    pub(super) fn subject(&mut self, subject: &'arena Expression<'arena>) -> Subject<'arena> {
        if matches!(
            subject.unparenthesized(),
            Expression::Literal(Literal::True(_))
        ) {
            return Subject::True;
        }
        self.value(subject);
        Subject::Value(subject)
    }

    pub(super) fn arm(
        &mut self,
        subject: &Subject<'arena>,
        equal: &str,
        condition: &'arena Expression<'arena>,
    ) -> Test {
        match subject {
            Subject::True => self.test(condition, true),
            Subject::Value(subject) => {
                self.value(condition);
                let key = self.equality(subject, equal, condition);
                self.question(key, [subject, condition], true)
            }
        }
    }

    pub(super) fn choice_of_arms(&mut self, choice: &'arena Match<'arena>) -> Value {
        let subject = self.subject(choice.expression);
        let mut arms = vec![];
        let mut default = None;
        for arm in choice.arms.iter() {
            match arm {
                MatchArm::Expression(arm) => arms.push(arm),
                MatchArm::Default(arm) => default = Some(arm.expression),
            }
        }
        let is_incomplete = self
            .body
            .incomplete_matches
            .contains(&choice.expression.span());
        if default.is_none() && !is_incomplete {
            default = arms.pop().map(|arm| arm.expression);
        }
        self.arms(choice, &subject, &arms, default)
    }

    fn arms(
        &mut self,
        choice: &'arena Match<'arena>,
        subject: &Subject<'arena>,
        arms: &[&'arena MatchExpressionArm<'arena>],
        default: Option<&'arena Expression<'arena>>,
    ) -> Value {
        let Some((arm, others)) = arms.split_first() else {
            if let Some(default) = default {
                return self.value(default);
            }
            self.step(choice, Action::Throw(Throw::New(vec![NO_ARM.to_string()])));
            return Value::Plain;
        };
        let test = self.any_condition(subject, arm);
        let then = self.branch(|reader| reader.value(arm.expression));
        let otherwise = self.branch(|reader| reader.arms(choice, subject, others, default));
        self.choice_of_values(*arm, test, then, otherwise)
    }

    fn any_condition(
        &mut self,
        subject: &Subject<'arena>,
        arm: &'arena MatchExpressionArm<'arena>,
    ) -> Test {
        let mut conditions = arm.conditions.iter();
        let first = conditions.next().expect("an arm has a condition");
        let first = self.arm(subject, "===", first);
        conditions.fold(first, |test, condition| {
            let (steps, second) = self.branch(|reader| reader.arm(subject, "===", condition));
            let second = Box::new(Check {
                steps,
                test: second,
            });
            Test::Either(Box::new(test), second)
        })
    }
}
