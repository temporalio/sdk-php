use super::Result;
use crate::engine::frame::{Bound, Frame, Held};
use crate::engine::object::{Class, Field, Function, Target};
use crate::engine::{Engine, Outcome};
use crate::value::{Slot, Value};
use std::rc::Rc;
use twa_ir::graph::{Constant, Creation, FunctionId, Link, Name, Operand};
use twa_php::late::{Base, Place};

impl Engine<'_> {
    pub fn new_known(&mut self, frame: &mut Frame, creation: &Creation) -> Outcome<Held> {
        match creation {
            Creation::Object { class, fields } => self.new_fields(frame, class, fields),
            Creation::Closure { function, captures } => {
                if captures.is_empty()
                    && let Some(bound) = self.bound_function(*function)?
                {
                    return self.closure_from(bound).map(Held::Value);
                }
                let Some(function) = self.own_function(*function) else { return Err(self.unknown("New", "a closure of a different file")) };

                self.create(frame, &Creation::Closure { function, captures: captures.clone() })
            }
            Creation::Method { owner, targets } => self.new_method(frame, owner, targets),
        }
    }

    pub fn own_function(&self, function: FunctionId) -> Option<FunctionId> {
        let position = self.bound.graph.as_ref()?.source(function)?;

        Some(FunctionId((position + self.bound.first) as u32))
    }

    fn new_fields(&mut self, frame: &mut Frame, class: &Name, fields: &[(Name, Operand)]) -> Outcome<Held> {
        let class = self.required_class(class)?;
        let object = self.instantiate(&class)?;
        object.is_destructed.set(true);
        if self.bound.is_copy {
            object.reopened.replace((0..class.slots.len()).filter(|position| class.slots[*position].flags.is_readonly).collect());
        }
        let is_kept = |name: &Name| class.is_named("Throwable") && &**name == "trace";
        for (name, operand) in fields.iter().filter(|(name, _)| !is_kept(name)) {
            let held = self.held(frame, operand)?;
            let Some(position) = class.properties.get(name).copied() else {
                let line = frame.activation.line.get();
                self.find("a plain step", Result::Hole, line, format!("the field {name} of a new object"));
                continue;
            };
            object.fields.borrow_mut()[position] = if matches!(held, Held::Empty) { Field::Uninitialized } else { Field::Set(held.into_slot()) };
        }

        Ok(Held::Value(Value::Object(object)))
    }

    pub fn field_of(&mut self, frame: &mut Frame, place: &Place) -> Outcome<Held> {
        if let (Base::Value(object), [Link::Field(Operand::Constant(Constant::Text(name)))]) = (&place.base, &place.links[..])
            && let Value::Object(object) = self.operand(frame, object)?
        {
            let position = object.class.properties.get(&*String::from_utf8_lossy(name)).copied();
            let slot = position.and_then(|position| match &object.fields.borrow()[position] {
                Field::Set(slot) => Some(slot.clone()),
                _ => None,
            });

            return Ok(match slot {
                Some(Slot::Reference(shared)) => Held::Cell(shared),
                Some(Slot::Value(value)) => Held::Value(value),
                None => Held::Empty,
            });
        }

        Err(self.unknown("Load", "a place without a mode"))
    }

    fn new_method(&mut self, frame: &mut Frame, owner: &Operand, targets: &[(Name, FunctionId)]) -> Outcome<Held> {
        let owner = self.operand(frame, owner)?;
        let Value::Object(object) = &owner else {
            if let Value::Unknown(unknown) = &owner {
                return Err(self.unknown_value(unknown));
            }
            let name = targets.first().and_then(|(_, function)| self.own_function(*function));
            let name = name.map(|function| self.compiled[function.0 as usize].routine.name.clone()).unwrap_or_default();

            return Err(self.error(format!("Call to a member function {name}() on {}", owner.value_name())));
        };
        let found = targets.iter().find(|(class, _)| object.class.name.eq_ignore_ascii_case(class)).map(|(_, function)| *function);
        let own = found.and_then(|function| self.own_function(function));
        let scope = found.and_then(|function| self.bound.graph.as_ref()?.called(function)).map(|(scope, _)| scope);
        let Some(method) = own.and_then(|own| self.method_with(&object.class, own, scope.as_ref())) else {
            self.find("Call", Result::Hole, frame.activation.line.get(), "a class of the object that the graph does not know");

            return Err(self.unknown("Call", "a class of the object that the graph does not know"));
        };

        Ok(Held::Call(Box::new(Bound {
            this: Some(object.clone()),
            scope: method.scope.and_then(|scope| self.classes_by_id.get(&scope)).cloned(),
            late: Some(object.class.clone()),
            ..Bound::plain(Target::User(method))
        })))
    }

    pub fn method_with(&self, class: &Rc<Class>, own: FunctionId, scope: Option<&Name>) -> Option<Rc<Function>> {
        let classes: Vec<_> = std::iter::successors(Some(class.clone()), |class| class.parent.clone()).collect();
        let is_own = |method: &&Rc<Function>| method.id == own && method.owner.as_ref() == scope;
        let mut found: Vec<_> = classes.iter().flat_map(|class| class.methods.values().filter(is_own)).cloned().collect();
        let named = found.iter().position(|method| self.bound.name.as_ref().is_some_and(|name| method.name.eq_ignore_ascii_case(name)));

        named.or(if found.is_empty() { None } else { Some(0) }).map(|position| found.swap_remove(position))
    }
}
