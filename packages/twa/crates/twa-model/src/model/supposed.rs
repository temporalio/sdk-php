use super::{Inputs, delivery, message_text, quote};
use crate::export::quoted;
use crate::world::{Supposed, supposed};

const NOTHING: &str = "[kind |-> \"\", name |-> \"\"]";

impl Inputs<'_> {
    pub(super) fn supposed(&self) -> String {
        let starts = self
            .starts
            .iter()
            .enumerate()
            .map(|(number, values)| (format!("event.event = \"start\" /\\ event.arguments = \"Start{number}\""), supposed(values)));
        let declared = self
            .handlers
            .iter()
            .flat_map(|handler| handler.deliveries.iter().map(|values| (handler.kind, delivery(self.index, &handler.message.name, values), supposed(values))));
        let registered = self.registered.iter().map(|own| (own.kind, message_text(&own.name, &own.arguments), own.supposed.clone()));
        let messages = declared.chain(registered).map(|(kind, message, name)| (format!("event.event = \"{kind}\" /\\ event.message = {message}"), name));
        let results = self.results.iter().flat_map(|(operation, own)| {
            let reply = format!("event.event = \"reply\" /\\ name = {} /\\ event.ok /\\ event.value[event.id]", quote(operation));

            own.iter().map(move |(value, name)| (format!("{reply} = {value}"), name.clone()))
        });
        let case = |(condition, supposed): (String, Option<Supposed>)| {
            let Supposed { kind, text } = supposed?;

            Some(format!("{condition} -> [kind |-> {}, name |-> {}]\n      [] ", quoted(kind.as_bytes()), quoted(text.as_bytes())))
        };
        let cases: String = starts.chain(messages).chain(results).filter_map(case).collect();

        if cases.is_empty() { NOTHING.into() } else { format!("CASE {cases}OTHER -> {NOTHING}") }
    }
}
