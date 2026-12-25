use crate::facts::{Facts, Undeclared};
use crate::rule::{Definition, Found, FoundAt, Rule};

pub struct UndeclaredInput;

impl Rule for UndeclaredInput {
    fn definition(&self) -> Definition {
        Definition {
            code: "undeclared-input",
            reason: "undeclared input",
            message: "The workflow method does not declare it, thus the SDK decodes it without a type. Declare the parameter in the workflow method too.",
            covers_packages: true,
        }
    }

    fn check(&self, facts: &Facts<'_>) -> Vec<Found> {
        facts.undeclared_input().into_iter().map(found).collect()
    }
}

fn found(Undeclared { file, line, method, parameter }: Undeclared) -> Found {
    Found::new(FoundAt::Declaration { file, line, name: method }, format!("${parameter}"))
}
