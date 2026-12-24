use super::STEP_END;
use super::check::{Check, Test, Verdict};
use super::counted::label;
use super::message::Failure;
use super::names::Names;
use super::rule::{Call, Expression, Kind, Rule};
use crate::error::{Error, Result};
use crate::tla;
use indexmap::IndexMap;

pub fn compile(rules: &IndexMap<String, Rule>, names: &Names, bounded: bool) -> Result<Vec<Check>> {
    let mut checks = vec![];
    for (name, rule) in rules {
        if !tla::is_identifier(name) {
            return Err(Error::Project(format!("The rule name {name} is not an identifier.")));
        }
        let expression = |expression: &Expression| names.expression(expression, name);
        let violated = format!("The rule {name} is violated.");
        let applies = |condition: String, test: &Expression, before_the_bound: bool| Check {
            formula: if before_the_bound { format!("~(({condition}) /\\ ~Cut(state))") } else { format!("~({condition})") },
            ..Check::new(
                name,
                format!("{name}Applies"),
                false,
                false,
                Failure::Applies(serde_json::json!(test).to_string()),
                Verdict::Vacuous,
                Test::Exists { test: test.clone(), uncut: before_the_bound },
            )
        };
        let goal = |goal: String, test: &Expression| Check {
            formula: format!("~({goal})"),
            ..Check::new(
                name,
                format!("{name}Reaches"),
                false,
                false,
                Failure::Reaches(serde_json::json!(test).to_string()),
                Verdict::Vacuous,
                Test::Exists { test: test.clone(), uncut: false },
            )
        };
        let cut = |goal: String| if bounded { format!("({goal}) \\/ Cut(state)") } else { goal };
        let check = |formula: String, temporal: bool, test: Test| Check {
            formula,
            ..Check::new(name, name.clone(), temporal, true, Failure::Message(violated.clone()), Verdict::Violated, test)
        };
        let not = |test: &Expression| Expression::Not(Box::new(test.clone()));
        let first = checks.len();
        match &rule.kind {
            Kind::Always(test) => checks.push(check(expression(test)?, false, Test::Always(test.clone()))),
            Kind::Never(test) => checks.push(check(format!("~({})", expression(test)?), false, Test::Always(not(test)))),
            Kind::When { condition: test, then } => {
                let condition = expression(test)?;
                let implies = Expression::Implies(Box::new(test.clone()), Box::new(then.clone()));
                checks.push(check(format!("({condition}) => ({})", expression(then)?), false, Test::Always(implies)));
                checks.push(applies(condition, test, false));
            }
            Kind::Eventually(test) => {
                let formula = expression(test)?;
                checks.push(check(format!("<>({})", cut(formula.clone())), true, Test::Eventually(test.clone())));
                checks.extend(bounded.then(|| goal(formula, test)));
            }
            Kind::LeadsTo { from: source, to: target } => {
                let (from, to) = (expression(source)?, expression(target)?);
                checks.push(check(format!("({from}) ~> ({})", cut(to.clone())), true, Test::LeadsTo(source.clone(), target.clone())));
                checks.push(applies(from, source, bounded));
                checks.extend(bounded.then(|| goal(to, target)));
            }
            Kind::Reachable(test) => checks.push(Check {
                formula: format!("~({})", expression(test)?),
                ..Check::new(
                    name,
                    name.clone(),
                    false,
                    false,
                    Failure::Reachable(names.undelivered.clone()),
                    Verdict::Violated,
                    Test::Exists { test: test.clone(), uncut: false },
                )
            }),
            Kind::Step { from: source, to } => {
                let from = expression(source)?;
                let formula = format!("[][({from}) /\\ ~Runtime!Holds(batch', {{\"lost\"}}) => ({})'{STEP_END}", expression(to)?);
                checks.push(check(formula, true, Test::Step(source.clone(), to.clone())));
                checks.push(applies(from, source, false));
            }
        }
        let counted = names.received.take();
        let logged = names.logged.take();
        let queried = names.queried.take();
        for check in &mut checks[first..] {
            check.counted.clone_from(&counted);
            check.queried.clone_from(&queried);
            if !check.temporal {
                check.formula = format!("(Status = Status) /\\ ({})", check.formula);
            }
            check.logged = logged;
        }
    }

    Ok(checks)
}

pub fn queried(checks: &[Check]) -> Vec<&Call> {
    let mut unique: Vec<&Call> = vec![];
    for call in checks.iter().flat_map(|check| &check.queried) {
        if unique.iter().all(|other| label(other) != label(call)) {
            unique.push(call);
        }
    }

    unique
}

pub fn initial(checks: &[Check]) -> Option<String> {
    let counted: IndexMap<&str, &str> = checks.iter().flat_map(|check| &check.counted).map(|(label, pattern)| (label.as_str(), pattern.as_str())).collect();
    let logged = checks.iter().any(|check| check.logged);
    if counted.is_empty() && !logged {
        return None;
    }
    let patterns: Vec<String> = counted.iter().map(|(label, pattern)| format!("({} :> {pattern})", tla::string(label))).collect();
    let patterns = if patterns.is_empty() { "<<>>".to_string() } else { patterns.join(" @@ ") };

    Some(format!("Runtime!Ghost({patterns}, {})", tla::boolean(logged)))
}
