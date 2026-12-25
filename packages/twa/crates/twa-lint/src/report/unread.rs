use std::collections::{BTreeMap, BTreeSet};
use twa_ir::graph::{Base, End, Instruction, Name, Nothing, Operand, Row, Site, Step};
use twa_ir::value::{Content, Links, Origins, Source, Value};
use twa_ir::values::{Language, Observer, Spot, View};
use twa_php::bind::Bind;
use twa_php::language::{Types, function_of};
use twa_php::late::{Callee, Instruction as Late, Late as Form};
use twa_temporal::sdk::{self, Kind};

const EACH_PATTERN: &str = "preg_replace_callback_array";
const CALLBACK: &str = "a callable value that is not known";

#[derive(Clone)]
pub(super) struct Unread {
    pub spot: Spot,
    pub kind: Name,
    pub cause: Name,
    pub is_value: bool,
    receiver: Origins,
}

pub(super) struct Seen<'a> {
    bind: &'a Bind<'a>,
    all: Vec<Unread>,
    at: BTreeMap<Site, BTreeSet<usize>>,
    inputs: BTreeMap<Site, Origins>,
}

impl<'a> Seen<'a> {
    pub fn new(bind: &'a Bind<'a>) -> Self {
        Self { bind, all: vec![], at: BTreeMap::new(), inputs: BTreeMap::new() }
    }

    pub fn calls(&self) -> impl Iterator<Item = (usize, &Unread)> {
        self.all.iter().enumerate().filter(|(_, unread)| !unread.is_value)
    }

    pub fn get(&self, number: usize) -> &Unread {
        &self.all[number]
    }

    pub fn roots(&self, number: usize, links: &Links, is_listed: &dyn Fn(&Unread) -> bool) -> BTreeSet<usize> {
        let mut seen = BTreeSet::from([number]);
        let mut pending = vec![number];
        let mut roots = BTreeSet::new();
        while let Some(number) = pending.pop() {
            let before = self.before(&self.all[number].receiver, links);
            if before.is_empty() && is_listed(&self.all[number]) {
                roots.insert(number);
            }
            pending.extend(before.into_iter().filter(|number| seen.insert(*number)));
        }

        roots
    }

    fn before(&self, origins: &Origins, links: &Links) -> BTreeSet<usize> {
        let mut sources = links.all_before_each(origins);
        let mut pending: Vec<_> = sources.iter().cloned().collect();
        let mut found = BTreeSet::new();
        while let Some(source) = pending.pop() {
            let Source::Step(site) = source else { continue };
            if let Some(own) = self.at.get(&site) {
                found.extend(own);
            } else if let Some(origins) = self.inputs.get(&site) {
                pending.extend(links.all_before_each(origins).into_iter().filter(|source| sources.insert(source.clone())));
            }
        }

        found
    }

    fn receiver(&self, site: Site, view: &dyn View) -> Origins {
        let routine = self.bind.routine(site.function);
        let step = routine.blocks.get(site.block as usize).and_then(|block| block.steps.get(site.step as usize));
        let receiver = step.and_then(|step| match &step.instruction {
            Late::Late(Form::Call(called)) => object(&called.callee),
            Late::Late(Form::Prepare(callee)) => object(callee),
            instruction => instruction.places().first().and_then(|place| match &place.base {
                Base::Slot(slot) => Some(Operand::Slot(*slot)),
                Base::Value(value) => Some(value.clone()),
                Base::Global(_) | Base::Late(_) => None,
            }),
        });

        receiver.map(|receiver| view.value(&receiver).origins).unwrap_or_default()
    }

    fn add(&mut self, unread: Unread) {
        self.at.entry(unread.spot.site).or_default().insert(self.all.len());
        self.all.push(unread);
    }
}

fn unknown_callbacks<'v>(row: &Row, values: &'v [Value]) -> impl Iterator<Item = &'v Value> {
    let function = function_of(row).and_then(|(function, written)| written.is_none().then_some(function));
    let first = function.map_or(0, |function| usize::from(function.has_receiver()));
    let count = values.len().saturating_sub(first);
    let is_unknown = move |(position, value): &(usize, &Value)| match function {
        Some(function) if function.is_callback(*position, count) => !is_known(&value.content),
        Some(function) if function.name() == EACH_PATTERN && *position == 0 => !has_known_items(&value.content),
        _ => false,
    };

    values.iter().skip(first).enumerate().filter(is_unknown).map(|(_, value)| value)
}

fn is_known(callback: &Content) -> bool {
    callback.keep(|part| Types::of(part).has(Types::TEXT | Types::ARRAY | Types::ANY_OBJECT)).is_known_callable()
}

fn has_known_items(callbacks: &Content) -> bool {
    !callbacks.is_open() && callbacks.array().is_some_and(|shape| shape.values().all(|item| is_known(&item.content)))
}

fn object(callee: &Callee) -> Option<Operand> {
    match callee {
        Callee::Method { receiver: object, .. } | Callee::Value(object) => Some(object.clone()),
        _ => None,
    }
}

impl Observer for Seen<'_> {
    fn step(&mut self, spot: Spot, step: &Step<Nothing>, view: &dyn View) {
        match &step.instruction {
            Instruction::Unknown { kind, reason, .. } => {
                let receiver = self.receiver(spot.site, view);
                self.add(Unread { spot, kind: kind.clone(), cause: reason.clone(), is_value: false, receiver });
            }
            Instruction::Compute(row, operands) => {
                let values: Vec<_> = operands.iter().map(|operand| view.value(operand)).collect();
                for callback in unknown_callbacks(row, &values) {
                    let receiver = callback.origins.clone();
                    self.add(Unread { spot, kind: "Callable".into(), cause: CALLBACK.into(), is_value: false, receiver });
                }
                if let Some(operation) = sdk::method(&row.name).and_then(|method| method.operation) {
                    let operation = operation(&values.iter().map(|value| value.content.clone()).collect::<Vec<_>>());
                    let cause = result(operation.kind, &operation.names).into();
                    self.add(Unread { spot, kind: "Result".into(), cause, is_value: true, receiver: Origins::default() });
                } else {
                    let origins = values.iter().flat_map(|value| value.origins.iter()).cloned().collect();
                    self.inputs.insert(spot.site, origins);
                }
            }
            _ => {}
        }
    }

    fn end(&mut self, spot: Spot, end: &End, view: &dyn View) {
        if let End::Suspend { value, .. } = end {
            self.inputs.insert(spot.site, view.value(value).origins);
        }
    }
}

fn result(kind: Kind, names: &[String]) -> String {
    let kind = match kind {
        Kind::Activity | Kind::LocalActivity => "activity",
        Kind::ChildWorkflow => "child workflow",
        Kind::Nexus => "Nexus operation",
        Kind::External => "external workflow",
    };
    let name = if names.is_empty() { "with a name that is not known".into() } else { names.join(" or ") };

    format!("an object from the result or the failure of the {kind} {name}")
}
