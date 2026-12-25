use crate::ast::{Argument, Node, Statement};
use crate::compiler::CONSTRUCTOR;
use crate::error::Result;
use crate::project::Project;
use crate::types::argument;

const APPLICATION_FAILURE: &str = "Temporal\\Exception\\Failure\\ApplicationFailure";

pub(super) struct ApplicationFailure {
    pub is_final: Option<bool>,
    pub kind: Option<String>,
}

impl ApplicationFailure {
    pub fn of(project: &Project, class: &str, arguments: &[Argument], scope: &str) -> Result<Option<Self>> {
        if !project.is_a(class, APPLICATION_FAILURE)? {
            return Ok(None);
        }
        let constructor = project.method(class, CONSTRUCTOR)?.filter(|method| method.scope != APPLICATION_FAILURE);
        let Some(constructor) = constructor.filter(|_| class != APPLICATION_FAILURE) else {
            let value = |position, name| argument(arguments, position, name).and_then(|value| project.evaluate(value, scope).ok());

            return Ok(Some(Self {
                is_final: value(2, "nonRetryable").and_then(|value| value.as_bool()),
                kind: value(1, "type").and_then(|value| value.as_str().map(String::from)),
            }));
        };

        match parent_arguments(&constructor.body) {
            Some(given) => Self::of(project, &project.parent(&constructor.scope)?, given, &constructor.scope),
            None => Ok(Some(Self { is_final: None, kind: None })),
        }
    }
}

fn parent_arguments(body: &[Statement]) -> Option<&[Argument]> {
    let mut found = None;
    for statement in body {
        statement.walk(&mut |statement| {
            for expression in statement.expressions() {
                expression.walk(&mut |part| match &part.node {
                    Node::StaticMethod { class, name, arguments } if class == "parent" && name == CONSTRUCTOR => found = Some(arguments.as_slice()),
                    _ => {}
                });
            }
        });
    }

    found
}
