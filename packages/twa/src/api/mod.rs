pub mod exceptions;
pub mod facade;
pub mod failures;
pub mod getters;
pub mod given;
pub mod info;
pub mod kinds;
pub mod limits;
pub mod mutex;
pub mod objects;
pub mod observed;
pub mod options;
pub mod promises;
pub mod retries;
pub mod scopes;
pub mod stubs;

use crate::ast::{Argument, At, Expr};
use crate::error::Result;
use crate::types::{Environment, StubOptions, Types, argument};
use indexmap::IndexMap;
use std::rc::Rc;

pub struct Call<'a> {
    pub at: &'a At,
    pub name: &'a str,
    pub arguments: &'a [Argument],
}

impl<'a> Call<'a> {
    pub fn first(&self) -> Option<&'a Expr> {
        self.arguments.first().map(|argument| &argument.value)
    }

    pub fn argument(&self, position: usize, name: &str) -> Option<&'a Expr> {
        argument(self.arguments, position, name)
    }

    pub fn values(&self, position: usize) -> Vec<&'a Expr> {
        self.arguments.iter().skip(position).map(|argument| &argument.value).collect()
    }

    pub fn class(&self, types: &Types, environment: &Rc<Environment>) -> Result<Option<String>> {
        self.first().map(|class| types.class_text(class, environment)).transpose()
    }

    pub fn options(&self, types: &Types, position: usize, environment: &Rc<Environment>) -> Result<StubOptions> {
        types.stub_options(self.argument(position, "options"), environment)
    }
}

const FIELDS: &str = "RunFields";
const INSTANCE: &str = "Runtime == INSTANCE WorkflowRuntime\n";

pub fn with_fields(specification: &str, initial: &str, fields: &IndexMap<&'static str, &'static str>) -> (String, String) {
    if fields.is_empty() {
        return (specification.into(), initial.into());
    }
    let fields: Vec<String> = fields.iter().map(|(field, value)| format!("{field} |-> {value}")).collect();

    (specification.replacen(INSTANCE, &format!("{INSTANCE}{FIELDS} == [{}]\n", fields.join(", ")), 1), format!("({FIELDS} @@ {initial})"))
}

pub fn initial(model: &str, module: &str) -> String {
    let initial = format!("{model}Runtime!Initial");

    if module.contains(&format!("\n{FIELDS} == ")) { format!("({model}{FIELDS} @@ {initial})") } else { initial }
}
