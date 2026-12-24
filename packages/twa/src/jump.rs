use crate::ast::{Kind, Statement};
use std::rc::Rc;

pub fn structured(mut statements: Vec<Statement>) -> Vec<Statement> {
    let label = statements.iter().position(|statement| matches!(&statement.kind, Kind::Label(label) if mentions(&statements, label)));
    let Some(position) = label else { return statements };
    let mut after = statements.split_off(position + 1);
    let Some(Statement { kind: Kind::Label(label), .. }) = statements.pop() else { return statements };
    if mentions(&statements, &label) {
        statements = repeated(statements, &label, Kind::Break);
    }
    if mentions(&after, &label) {
        after = repeated(after, &label, Kind::Continue);
    }
    statements.extend(structured(after));

    statements
}

fn mentions(statements: &[Statement], label: &str) -> bool {
    let mut found = false;
    for statement in statements {
        statement.walk(&mut |inner| found |= matches!(&inner.kind, Kind::Goto(target) if target == label));
    }

    found
}

fn repeated(mut body: Vec<Statement>, label: &str, jump: fn(usize) -> Kind) -> Vec<Statement> {
    let Some(at) = body.first().map(|statement| statement.at.clone()) else { return body };
    replace(&mut body, label, jump, 0);
    body.push(Statement { at: at.clone(), kind: Kind::Break(1) });

    vec![Statement { at, kind: Kind::For { init: vec![], conditions: vec![], advance: vec![], body } }]
}

fn replace(statements: &mut [Statement], label: &str, jump: fn(usize) -> Kind, depth: usize) {
    for statement in statements {
        match &mut statement.kind {
            Kind::Goto(target) if target == label => statement.kind = jump(depth + 1),
            Kind::Break(level) | Kind::Continue(level) if *level > depth => *level += 1,
            Kind::If { clauses, otherwise } => {
                for (_, body) in clauses {
                    replace(body, label, jump, depth);
                }
                replace(otherwise, label, jump, depth);
            }
            Kind::Block(body) => replace(body, label, jump, depth),
            Kind::For { body, .. } | Kind::Foreach { body, .. } | Kind::DoWhile { body, .. } => replace(body, label, jump, depth + 1),
            Kind::Switch { cases, .. } => {
                for case in cases {
                    replace(&mut case.body, label, jump, depth + 1);
                }
            }
            Kind::Try { body, catches, finally } => {
                replace(body, label, jump, depth);
                for catch in catches {
                    replace(&mut catch.body, label, jump, depth);
                }
                if let Some(finally) = finally {
                    replace(Rc::<Vec<Statement>>::make_mut(finally), label, jump, depth);
                }
            }
            _ => {}
        }
    }
}
