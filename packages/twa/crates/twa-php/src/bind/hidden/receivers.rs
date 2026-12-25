use super::super::Bind;
use super::with;
use crate::language::Function;
use twa_ir::value::{Classes, Content};
use twa_ir::values::{Gives, HiddenCall, Taken};

pub(super) struct Receiver {
    pub class: &'static str,
    pub methods: &'static [&'static str],
    pub runs: &'static str,
    arguments: &'static [Taken],
}

const PAIR: &[Taken] = &[Taken::Unknown, Taken::Unknown];
const ORDERED: &[&str] = &["insert", "extract", "next"];

pub(super) const RECEIVERS: [Receiver; 5] = [
    Receiver { class: "SplHeap", methods: ORDERED, runs: "compare", arguments: PAIR },
    Receiver { class: "SplPriorityQueue", methods: ORDERED, runs: "compare", arguments: PAIR },
    Receiver {
        class: "SplObjectStorage",
        methods: &["attach", "detach", "contains", "offsetget", "offsetset", "offsetexists", "offsetunset"],
        runs: "getHash",
        arguments: &[Taken::Operand(1)],
    },
    Receiver { class: "SplObjectStorage", methods: &["addall", "removeall", "removeallexcept"], runs: "getHash", arguments: &[Taken::Unknown] },
    Receiver { class: "FilterIterator", methods: &["rewind", "next"], runs: "accept", arguments: &[] },
];

impl Receiver {
    pub fn of(function: Function) -> impl Iterator<Item = &'static Self> {
        let method = function.name().split_once("::").map(|(_, method)| method);

        RECEIVERS.iter().filter(move |receiver| method.is_some_and(|method| receiver.methods.contains(&method)))
    }
}

impl Bind<'_> {
    pub(super) fn hidden_in_receiver(&self, function: Function, operands: &[Content]) -> impl Iterator<Item = HiddenCall> {
        Receiver::of(function).filter_map(|receiver| with(self.hidden_of(receiver.class, 0, operands, receiver.runs, Gives::Nothing), receiver.arguments))
    }

    pub(super) fn hidden_of(&self, above: &str, operand: usize, operands: &[Content], method: &str, gives: Gives) -> Option<HiddenCall> {
        let call = self.hidden(operand, operands, method, gives)?;
        let count = call.targets.len();
        let targets: Vec<_> = call.targets.into_iter().filter(|(class, _)| self.is_a(class, above)).collect();
        let is_certain = call.is_certain && targets.len() == count;

        (!targets.is_empty()).then_some(HiddenCall { targets, is_certain, ..call })
    }
}
