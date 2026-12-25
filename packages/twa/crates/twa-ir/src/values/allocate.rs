use super::language::Language;
use super::machine::Machine;
use super::table::Fact;
use crate::graph::{Creation, FunctionId, Key, Name, Operand, Passing};
use crate::value::{Atom, Content, Kinds, Source, Value};

impl<L: Language> Machine<'_, '_, L> {
    fn new_pointer(&mut self, atom: Atom) -> Value {
        self.settle(Value::new(Content::atom(atom)))
    }

    pub(super) fn start_object(&mut self, class: Option<Name>, fields: impl IntoIterator<Item = Key>) {
        if self.values.heap.create(self.site, class, fields) {
            self.work.wake(&Fact::Object(self.site));
        }
    }

    fn store_own(&mut self, key: Key, value: &Value) {
        self.start_object(None, [key.clone()]);
        let own = self.values.cut(value, Source::Field(self.site, Some(key.clone())));
        if self.values.heap.store(self.site, Some(&key), own, &mut self.values.lost) {
            self.work.wake(&Fact::Object(self.site));
        }
    }

    pub(super) fn new_cell(&mut self, value: &Value) -> Value {
        let pointer = self.new_pointer(Atom::Cell(self.site));
        self.start_object(None, [Key::Content]);
        self.store_field(&pointer, Some(&Key::Content), value);

        pointer
    }

    pub(super) fn create(&mut self, creation: &Creation) -> Value {
        match creation {
            Creation::Object { class, fields } => {
                let unseen = self.values.unseen.get(&self.site).cloned().unwrap_or_default();
                self.start_object(Some(class.clone()), fields.iter().map(|(name, _)| Key::text(name)).chain(unseen.iter().cloned()));
                let values = self.read_all(fields.iter().map(|(_, value)| value));
                let pointer = self.new_pointer(Atom::Object(self.site, class.clone()));
                for ((name, start), value) in fields.iter().zip(&values) {
                    let key = Key::text(name);
                    let is_filled = self.values.language.is_filled(class, &key);
                    if is_filled {
                        self.values.heap.fill(self.site, key.clone());
                    }
                    if !unseen.contains(&key) && !(is_filled && *start == Operand::ABSENT) {
                        self.store_field(&pointer, Some(&key), value);
                    }
                }

                pointer
            }
            Creation::Closure { function, captures } => {
                let flow = self.values.flow_of(*function);
                let mut values = self.read_all(captures);
                for (value, parameter) in values.iter_mut().zip(&flow.routine.captures) {
                    if parameter.passing == Passing::Value {
                        *value = self.dereference(value.clone());
                    }
                }
                let pointer = self.new_pointer(Atom::Closure(self.site, *function));
                for (index, value) in values.iter().enumerate() {
                    self.store_own(capture(index), value);
                }

                pointer
            }
            Creation::Method { owner, targets } => {
                let owner = self.read(owner);
                let owners = self.owners(&owner, targets);
                let methods = Content::atoms_of(owners.iter().map(|(function, _)| Atom::Method(self.site, *function)));
                let pointer = self.settle(Value::new(methods));
                for (function, owner) in owners {
                    self.store_own(method_owner(function), &owner);
                }

                pointer
            }
        }
    }

    pub(super) fn owners(&self, owner: &Value, targets: &[(Name, FunctionId)]) -> Vec<(FunctionId, Value)> {
        let content = &owner.content;
        let mut owners: Vec<(FunctionId, Value)> = vec![];
        for (class, function) in targets {
            let is_own = |atom: &Atom| matches!(atom, Atom::Object(_, own) if own == class);
            let mut part = content.split(is_own).0;
            let is_open = content.kinds().has(Kinds::OBJECT) || content.classes().iter().any(|parent| self.values.language.is_a(class, parent));
            if is_open {
                part.join(&Content::instance(class.clone()), &mut vec![]);
            }
            match owners.iter_mut().find(|(own, _)| own == function) {
                _ if part.is_nothing() => {}
                Some((_, value)) => drop(value.content.join(&part, &mut vec![])),
                None => owners.push((*function, Value { content: part, name: None, origins: owner.origins.clone() })),
            }
        }

        owners
    }
}

pub(super) fn capture(index: usize) -> Key {
    Key::Int(i64::try_from(index).expect("fewer than 2^63 captures"))
}

pub(super) fn method_owner(function: FunctionId) -> Key {
    Key::Int(i64::from(function.0))
}
