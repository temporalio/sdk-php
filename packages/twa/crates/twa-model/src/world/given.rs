use crate::checks::{COUNT, TEXT};
use twa_php::index::value::Value;

#[derive(Clone, Copy)]
pub enum Supposition {
    Text,
    Count,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Supposed {
    pub text: String,
    pub kind: &'static str,
}

#[derive(Clone, Debug)]
pub struct Given {
    pub value: Value,
    pub supposed: Option<Supposed>,
}

impl Given {
    pub fn known(value: Value) -> Self {
        Self { value, supposed: None }
    }

    pub fn supposed(value: Value, owner: &str, supposition: Supposition) -> Self {
        let (kind, text) = match supposition {
            Supposition::Text => (TEXT, "is a text that the code does not name"),
            Supposition::Count => (COUNT, "can have a different number of elements"),
        };

        Self { value, supposed: Some(Supposed { kind, text: format!("{owner} {text}") }) }
    }

    pub fn is_made_up(&self) -> bool {
        self.supposed.as_ref().is_some_and(|supposed| supposed.kind == TEXT)
    }
}

pub fn supposed(values: &[Given]) -> Option<Supposed> {
    let mut supposed: Vec<_> = values.iter().filter_map(|given| given.supposed.clone()).collect();
    supposed.sort_by_key(|supposed| supposed.kind != TEXT);

    supposed.into_iter().next()
}
