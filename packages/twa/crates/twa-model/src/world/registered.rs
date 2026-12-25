use super::alternatives::{Alternatives, Facts};
use super::{Given, Supposed, supposed, text};
use crate::sdk::MessageKind;
use std::collections::BTreeSet;
use twa_ir::graph::FunctionId;
use twa_ir::value::Source;
use twa_ir::values::Language;
use twa_php::bind::Bind;

const OTHER: &str = "other";

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Delivery {
    pub kind: &'static str,
    pub name: String,
    pub arguments: Vec<String>,
    pub supposed: Option<Supposed>,
}

impl Facts<'_> {
    pub fn registered(&self, bind: &Bind<'_>) -> BTreeSet<Delivery> {
        let mut all = BTreeSet::new();
        for handler in &self.asked.registered {
            let kind = match handler.kind {
                MessageKind::Query => continue,
                MessageKind::Signal => "signal",
                MessageKind::Update => "update",
            };
            for closure in &handler.closures {
                let (names, arguments) = match &handler.names {
                    Some(names) => (names.clone(), self.registered_arguments(bind, &names.join(", "), *closure)),
                    None => (self.dynamic_names(*closure), vec![(vec![], None)]),
                };
                let delivery = |name: &String| {
                    arguments
                        .iter()
                        .map(|(arguments, supposed)| Delivery { kind, name: name.clone(), arguments: arguments.clone(), supposed: supposed.clone() })
                        .collect::<Vec<_>>()
                };
                all.extend(names.iter().flat_map(delivery));
            }
        }

        all
    }

    fn registered_arguments(&self, bind: &Bind<'_>, method: &str, closure: FunctionId) -> Vec<(Vec<String>, Option<Supposed>)> {
        let routine = bind.routine(closure);
        let named = routine.parameters.iter().take_while(|parameter| !parameter.is_variadic).map(|parameter| routine.slots[parameter.slot].clone());
        let typed: Vec<_> = named.enumerate().map(|(position, name)| (name, bind.parameter_hint(closure, position))).collect();
        let count = typed.len();
        let given = self.arguments(method, closure, (0..).zip(typed));
        let complete = |values: Vec<Given>| {
            let unknown = std::iter::repeat_n("Opaque".to_string(), count - values.len());

            (values.iter().map(|given| text(self.index, &given.value)).chain(unknown).collect(), supposed(&values))
        };

        given.into_iter().map(complete).collect()
    }

    fn dynamic_names(&self, closure: FunctionId) -> Vec<String> {
        Alternatives::new(self, &[Source::Argument(closure, 0)]).texts().chain([OTHER.into()]).collect()
    }
}
