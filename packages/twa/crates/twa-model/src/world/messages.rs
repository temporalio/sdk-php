use super::alternatives::{Alternatives, Facts};
use super::{Deliveries, Given};
use twa_ir::graph::{FunctionId, Name};
use twa_ir::value::Source;
use twa_php::declaration::{Parameter, Type};
use twa_php::index::class::Method;

impl Facts<'_> {
    pub fn messages(&self, message: &str, handler: &Method, entry: FunctionId) -> Deliveries {
        let hint = |parameter: &Parameter| parameter.hint.as_ref().map(|hint| handler.scope.hint(hint));
        let parameters = handler.signature.parameters.iter().take_while(|parameter| !parameter.variadic);

        self.arguments(message, entry, (1..).zip(parameters.map(|parameter| (parameter.name.clone(), hint(parameter)))))
    }

    pub(super) fn arguments(&self, method: &str, entry: FunctionId, parameters: impl Iterator<Item = (u32, (Name, Option<Type>))>) -> Deliveries {
        let mut values = vec![];
        for (index, (name, hint)) in parameters {
            let each = Alternatives::new(self, &[Source::Argument(entry, index)]).each(&name, hint.as_ref(), &format!("${name} of {method}"));
            if each.is_empty() {
                break;
            }
            values.push(each);
        }

        one_change_at_a_time(&values)
    }
}

pub(super) fn one_change_at_a_time(parameters: &[Vec<Given>]) -> Deliveries {
    let first: Vec<_> = parameters.iter().map(|values| values[0].clone()).collect();
    let mut all = vec![first.clone()];
    for (position, values) in parameters.iter().enumerate() {
        for value in &values[1..] {
            let mut changed = first.clone();
            changed[position] = value.clone();
            all.push(changed);
        }
    }

    all
}
