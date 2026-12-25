use super::alternatives::{Alternatives, Facts};
use super::failures::{Questions, errors};
use super::implementation::Implementations;
use super::{Supposed, text};
use crate::sdk::Kind;
use std::collections::{BTreeMap, BTreeSet};
use twa_ir::value::Source;
use twa_php::declaration::Type;

pub type Results = BTreeMap<String, BTreeMap<String, Option<Supposed>>>;

#[derive(Debug)]
pub struct Operation {
    pub errors: String,
    pub is_external: bool,
}

impl Facts<'_> {
    pub fn results(&self) -> Results {
        let mut results = Results::new();
        for started in &self.asked.started {
            let sites = self.asked.started.iter().filter(|other| other.name == started.name).map(|other| Source::Step(other.site));
            let alternatives = Alternatives::new(self, &sites.collect::<Vec<_>>());
            let hint = started.operation.result.as_deref().map(declared);
            let values = alternatives.each(&started.name, hint.as_ref(), &format!("the result of {}", started.name));
            let own = results.entry(started.name.clone()).or_default();
            own.extend(values.iter().map(|given| (text(self.index, &given.value), given.supposed.clone())));
            if values.is_empty() {
                own.insert("Opaque".into(), None);
            }
        }

        results
    }

    pub fn operations(&self, questions: &Questions) -> BTreeMap<String, Operation> {
        let mut implementations = Implementations::new(self.index);
        let names: BTreeSet<_> = self.asked.started.iter().map(|own| &own.name).collect();
        let operation = |name: &String| {
            let started: Vec<_> = self.asked.started.iter().filter(|own| own.name == *name).collect();
            let errors = errors(&started, questions, &mut implementations);

            (name.clone(), Operation { errors, is_external: started.iter().all(|own| own.operation.kind == Kind::External) })
        };

        names.into_iter().map(operation).collect()
    }
}

fn declared(text: &str) -> Type {
    if let Some(inner) = text.strip_prefix('?') {
        return Type::Nullable(Box::new(declared(inner)));
    }

    match text {
        "null" => Type::Null,
        "void" => Type::Void,
        "bool" => Type::Bool,
        "true" => Type::True,
        "false" => Type::False,
        "int" => Type::Int,
        "float" => Type::Float,
        "string" => Type::Text,
        "array" => Type::Array,
        "mixed" => Type::Mixed,
        text if text.contains('|') => Type::Union(text.split('|').map(declared).collect()),
        class => Type::Class(class.trim_start_matches('\\').into()),
    }
}
