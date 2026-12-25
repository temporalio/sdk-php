use super::alternatives::{Alternatives, Facts};
use super::messages::one_change_at_a_time;
use super::{Deliveries, Given};
use twa_ir::graph::FunctionId;
use twa_ir::value::Source;
use twa_php::index::class::Method;
use twa_php::index::value::Value;

impl Facts<'_> {
    pub fn starts(&self, method: &Method, entry: FunctionId) -> Deliveries {
        let defaults: Vec<_> = self.index.routine(method.function).routine.parameters.iter().map(|parameter| parameter.default).collect();
        let mut values = vec![];
        for (index, (parameter, default)) in (0..).zip(method.signature.parameters.iter().zip(defaults)) {
            let hint = parameter.hint.as_ref().map(|hint| method.scope.hint(hint));
            let first = match default {
                _ if parameter.variadic => break,
                Some(default) => Some(self.index.typed_value(default, hint.as_ref(), &method.scope)).filter(|value| !matches!(value, Value::Object { .. })),
                None => self.first(&parameter.name, hint.as_ref()),
            };
            let Some(first) = first else { break };
            let owner = format!("${} of {}", parameter.name, method.name);
            let mut each = Alternatives::new(self, &[Source::Argument(entry, index)]).each(&parameter.name, hint.as_ref(), &owner);
            let own = each.iter().position(|given| given.value == first);
            if default.is_some() || own.is_none_or(|own| !each[own].is_made_up()) {
                let own = own.map(|own| each.remove(own)).filter(|own| !own.is_made_up());
                each.insert(0, own.unwrap_or_else(|| Given::known(first)));
            }
            values.push(each);
        }

        one_change_at_a_time(&values)
    }
}
