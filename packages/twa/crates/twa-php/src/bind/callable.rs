use super::target::Target;
use super::{Bind, Steps, text};
use crate::language::{Mode, Types};
use crate::late::{Callee, ClassReference};
use twa_ir::graph::{Creation, Instruction, Key, Link, Operand, Place, Reach};
use twa_ir::value::{Atom, Content};

const INVOKE: &str = "__invoke";
const NOT_KNOWN: &str = "a callable value that is not known";

impl Bind<'_> {
    pub(super) fn new_callable(&self, value: &Operand, steps: &mut Steps<'_>) -> Operand {
        let callable = self.callable(value, steps);

        match steps.content(&callable).single() {
            Some(Atom::Function(function)) => steps.emit(Instruction::New(Creation::Closure { function: *function, captures: vec![] })),
            _ => callable,
        }
    }

    pub(super) fn callable(&self, value: &Operand, steps: &mut Steps<'_>) -> Operand {
        if Types::of(&steps.content(value)).is_only(Types::CLOSURE) {
            return value.clone();
        }

        match self.called(value, steps) {
            Some(callee) => self.callee(&callee, steps),
            None => steps.unknown("Callable", NOT_KNOWN, Reach::Values(vec![value.clone()])),
        }
    }

    pub(super) fn known_callable(&self, value: &Operand, steps: &mut Steps<'_>) -> Option<Operand> {
        if is_closure(&steps.content(value)) {
            return None;
        }
        let callee = self.called(value, steps)?;

        match self.target(&callee, steps) {
            Target::Value(_) | Target::Methods { .. } | Target::Native { receiver: None, .. } | Target::Library { receiver: None, .. } => {
                Some(self.callee(&callee, steps))
            }
            _ => None,
        }
    }

    pub(super) fn value_target(&self, value: &Operand, steps: &mut Steps<'_>) -> Target {
        if is_closure(&steps.content(value)) {
            return Target::Value(value.clone());
        }

        match self.called(value, steps) {
            Some(callee) => self.target(&callee, steps),
            None => Target::Unknown(NOT_KNOWN.into()),
        }
    }

    fn called(&self, value: &Operand, steps: &mut Steps<'_>) -> Option<Callee> {
        if let Some(name) = steps.text(value) {
            return Some(match name.split_once("::") {
                Some((class, method)) => Callee::ClassMethod { class: named(class), name: Operand::text(method) },
                None => Callee::Function(vec![name.trim_start_matches('\\').into()]),
            });
        }
        let content = steps.content(value);
        if Types::of(&content).is_only(Types::OBJECT) {
            return Some(Callee::Method { receiver: value.clone(), name: Operand::text(INVOKE) });
        }
        let is_pair = Types::of(&content).is_only(Types::ARRAY) && !content.is_open();
        let shape = content.array().filter(|_| is_pair)?;
        let item = |position: i64| shape.get(Some(&Key::Int(position)), &mut vec![]).content;
        let (owner, method) = (item(0), text(&item(1))?);
        if owner.has_cells() || method.contains("::") {
            return None;
        }
        if let Some(class) = text(&owner) {
            return Some(Callee::ClassMethod { class: named(&class), name: Operand::text(&*method) });
        }
        if !Types::of(&owner).is_only(Types::OBJECT) {
            return None;
        }
        let place = Place::value(value.clone()).with(Link::Index(Operand::int(0)));
        let receiver = steps.emit(Instruction::Load(place, Mode::Value.row()));
        steps.learn(&receiver, owner);

        Some(Callee::Method { receiver, name: Operand::text(&*method) })
    }
}

fn is_closure(content: &Content) -> bool {
    Types::of(content).without(Types::NOTHING | Types::BOOL | Types::NUMBER).is_only(Types::CLOSURE)
}

fn named(class: &str) -> ClassReference {
    ClassReference::Named(class.trim_start_matches('\\').into())
}
