use super::given::Given;
use super::inputs::Inputs;
use super::language::Language;
use super::machine::Machine;
use crate::engine::ContextId;
use crate::graph::{FunctionId, Name, Row};
use crate::value::{Content, Source, Value};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gives {
    Operand,
    Result,
    Nothing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Taken {
    Operand(usize),
    Unknown,
}

#[derive(Clone, Debug)]
pub struct HiddenCall {
    pub operand: usize,
    pub is_of_items: bool,
    pub targets: Vec<(Name, FunctionId)>,
    pub arguments: Vec<Taken>,
    pub gives: Gives,
    pub is_certain: bool,
}

pub(super) enum After {
    Operands(Vec<Value>),
    Result(Value),
    Stop,
}

impl<L: Language> Machine<'_, '_, L> {
    pub(super) fn run_hidden(&mut self, row: &Row, mut operands: Vec<Value>) -> After {
        let mut seen = BTreeSet::new();
        while operands.iter().any(|operand| operand.content.has_objects() || operand.content.array().is_some()) {
            let contents: Vec<_> = operands.iter().map(|operand| operand.content.clone()).collect();
            let mut is_changed = false;
            for call in self.values.language.hidden(row, &contents) {
                let (returned, contexts) = self.call_hidden(&operands, &call);
                let is_new = contexts.into_iter().filter(|context| seen.insert((call.operand, *context))).count() > 0;
                match (call.gives, returned) {
                    (Gives::Operand, returned) if is_new => {
                        let is_kept = |part: &Content| !call.is_certain || !part.has_objects();
                        let mut content = operands[call.operand].content.keep(is_kept);
                        content.join(&returned.unwrap_or_default().content, &mut self.values.lost);
                        if content.is_nothing() {
                            return After::Stop;
                        }
                        operands[call.operand] = self.settle(Value::new(content));
                        is_changed = true;
                    }
                    (Gives::Result, returned) if call.is_certain => {
                        return returned.map_or(After::Stop, |returned| After::Result(self.settle(returned)));
                    }
                    _ => {}
                }
            }
            if !is_changed {
                break;
            }
        }

        After::Operands(operands)
    }

    fn call_hidden(&mut self, operands: &[Value], call: &HiddenCall) -> (Option<Value>, BTreeSet<ContextId>) {
        let own = operands[call.operand].clone();
        let owner = if call.is_of_items { self.raw_index(&own, None) } else { own };
        let owner = self.dereference(owner);
        let (mut result, mut all) = (None, BTreeSet::new());
        for (function, receiver) in self.owners(&owner, &call.targets) {
            let given: Vec<_> = (0..).zip(&call.arguments).map(|(index, taken)| Given::Value(self.taken(*taken, operands, function, index))).collect();
            let flow = self.values.flow_of(function);
            let (returned, contexts) = self.call_with(&flow, Inputs { receiver: Some(receiver), ..Inputs::default() }, &given);
            if let Some(returned) = returned {
                self.add_result(&mut result, &returned);
            }
            all.extend(contexts);
        }
        self.values.record.calls.entry((self.context, self.site)).or_default().extend(&all);

        (result, all)
    }

    fn taken(&mut self, taken: Taken, operands: &[Value], function: FunctionId, index: u32) -> Value {
        match taken {
            Taken::Operand(position) => operands.get(position).cloned().unwrap_or_default(),
            Taken::Unknown => self.settle(Value::unknown(Content::any(), Source::Argument(function, index))),
        }
    }
}
