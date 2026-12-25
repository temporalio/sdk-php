use super::turned::Turned;
use crate::entry;
use crate::sdk::{self, Handler, MessageKind, Operation, texts};
use std::collections::BTreeSet;
use twa_ir::graph::{Base, Constant, End, FunctionId, Instruction, Link, Name, Nothing, Operand, Place, Site, Step};
use twa_ir::questions::{Compared, Examined};
use twa_ir::value::{Atom, Content};
use twa_ir::values::{Observer, Spot, View};

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Started {
    pub name: String,
    pub operation: Operation,
    pub site: Site,
}

#[derive(Debug)]
pub struct Registered {
    pub kind: MessageKind,
    pub names: Option<Vec<String>>,
    pub closures: Vec<FunctionId>,
    pub spot: Spot,
}

#[derive(Debug, Default)]
pub struct Asked {
    pub compared: Compared,
    pub examined: Examined,
    pub turned: Turned,
    pub fields: BTreeSet<Name>,
    pub used: BTreeSet<(Name, Name)>,
    pub started: BTreeSet<Started>,
    pub registered: Vec<Registered>,
    pub details: BTreeSet<&'static str>,
    pub warned: BTreeSet<FunctionId>,
}

impl Observer for Asked {
    fn step(&mut self, spot: Spot, step: &Step<Nothing>, view: &dyn View) {
        self.compared.step(spot, step, view);
        if !is_sdk(&step.instruction) && !self.warned.contains(&spot.site.function) && view.can_warn(&step.instruction) {
            self.warned.insert(spot.site.function);
        }
        if !is_command(&step.instruction) {
            self.examined.step(spot, step, view);
            self.turned.step(spot, step, view);
        }
        if let Some(place) = place(&step.instruction) {
            self.used.extend(used(place, view));
        }
        match &step.instruction {
            Instruction::Load(place, _) if step.line != entry::LINE => self.fields.extend(place.links.iter().filter_map(field)),
            Instruction::Compute(row, operands) => {
                let Some(method) = sdk::method(&row.name) else { return };
                let contents: Vec<_> = operands.iter().map(|operand| view.value(operand).content).collect();
                if let Some(operation) = method.operation {
                    let operation = operation(&contents);
                    let started = |name: &String| Started { name: name.clone(), operation: operation.clone(), site: spot.site };
                    self.started.extend(operation.names.iter().map(started));
                }
                self.registered.extend(method.handler.map(|handler| registered(handler, &contents, spot)));
                self.details.extend(method.detail);
            }
            _ => {}
        }
    }

    fn end(&mut self, spot: Spot, end: &End, view: &dyn View) {
        self.examined.end(spot, end, view);
    }
}

fn is_command(instruction: &Instruction<Nothing>) -> bool {
    matches!(instruction, Instruction::Compute(row, _) if sdk::method(&row.name).is_some_and(|method| method.form.is_operation()))
}

fn is_sdk(instruction: &Instruction<Nothing>) -> bool {
    matches!(instruction, Instruction::Compute(row, _) if sdk::method(&row.name).is_some())
}

fn registered(handler: Handler, contents: &[Content], spot: Spot) -> Registered {
    let function = |atom: &Atom| match atom {
        Atom::Function(function) | Atom::Closure(_, function) | Atom::Method(_, function) => Some(*function),
        _ => None,
    };
    let closures = contents[handler.closure].atoms().iter().filter_map(function).collect();

    Registered { kind: handler.kind, names: handler.name.map(|position| texts(&contents[position])), closures, spot }
}

fn place(instruction: &Instruction<Nothing>) -> Option<&Place<Nothing>> {
    match instruction {
        Instruction::Load(place, _) | Instruction::Store(place, _) | Instruction::Unset(place) | Instruction::Bind(place, _) | Instruction::Refer(place) => {
            Some(place)
        }
        _ => None,
    }
}

fn used(place: &Place<Nothing>, view: &dyn View) -> BTreeSet<(Name, Name)> {
    let base = match &place.base {
        Base::Slot(slot) => Operand::Slot(*slot),
        Base::Value(value) => value.clone(),
        Base::Global(_) => return BTreeSet::new(),
        Base::Late(late) => match *late {},
    };
    let mut used = BTreeSet::new();
    let mut value = view.value(&base);
    for link in &place.links {
        if let Some(name) = field(link) {
            used.extend(value.content.atoms().iter().filter_map(class).map(|class| (class, name.clone())));
        }
        value = view.part(&value, link);
    }

    used
}

fn class(atom: &Atom) -> Option<Name> {
    if let Atom::Object(_, class) = atom { Some(class.clone()) } else { None }
}

fn field(link: &Link) -> Option<Name> {
    match link {
        Link::Field(Operand::Constant(Constant::Text(name))) => std::str::from_utf8(name).ok().map(Into::into),
        _ => None,
    }
}
