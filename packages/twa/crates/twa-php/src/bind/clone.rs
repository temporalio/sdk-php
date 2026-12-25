use super::{Bind, Steps};
use crate::declaration::ClassKind;
use crate::index::class::Class;
use crate::index::source::Origin;
use crate::language::{Operator, Types};
use std::rc::Rc;
use twa_ir::graph::{Creation, Instruction, Link, Operand, Place, Reach};
use twa_ir::value::Atom;

const CLONED: &str = "__clone";
const MAGIC: [&str; 2] = ["__get", "__set"];

impl Bind<'_> {
    pub(super) fn clone(&self, object: &Operand, steps: &mut Steps<'_>) -> Operand {
        if Types::of(&steps.content(object)).has(Types::CLOSURE) {
            return steps.unknown("Clone", "a copy of a closure", Reach::Values(vec![object.clone()]));
        }
        let Some(class) = self.cloned_class(object, steps) else { return steps.operator(Operator::Clone, vec![object.clone()]) };
        let names: Vec<_> = self.fields(&class).into_iter().map(|(name, _)| name).collect();
        let mut fields = vec![];
        for name in names {
            let place = Place::value(object.clone()).with(Link::Field(Operand::text(&*name)));
            fields.push((name, steps.emit(Instruction::Load(place, Operator::Copy.row()))));
        }
        let copy = steps.emit(Instruction::New(Creation::Object { class: class.name().clone(), fields }));
        if let Ok(Some(method)) = class.method(CLONED) {
            let function = self.scoped(&method, class.name());
            let method = steps.emit(Instruction::New(Creation::Method { owner: copy.clone(), targets: vec![(class.name().clone(), function)] }));
            steps.emit(Instruction::Call(method, vec![]));
        }
        self.destroyed(&class, &copy, steps);

        copy
    }

    fn cloned_class(&self, object: &Operand, steps: &Steps<'_>) -> Option<Rc<Class>> {
        let content = steps.content(object);
        let Some(Atom::Object(_, first)) = content.atoms().iter().next() else { return None };
        let is_same = |atom: &Atom| matches!(atom, Atom::Object(_, class) if class == first);
        let class = self.index.class(first).ok().filter(|_| !content.is_open() && content.atoms().iter().all(is_same))?;
        let is_php = std::iter::successors(Some(&class), |class| class.parent.as_ref())
            .any(|class| self.index.unit_of(class).is_some_and(|unit| unit.origin == Origin::Php));
        let has_magic = MAGIC.iter().any(|name| class.method(name).map_or(true, |method| method.is_some()));
        let is_whole = !is_php && !has_magic && class.declaration.kind == ClassKind::Class && self.method_of(&class, CLONED, &self.here(steps)).is_ok();

        is_whole.then_some(class)
    }
}
