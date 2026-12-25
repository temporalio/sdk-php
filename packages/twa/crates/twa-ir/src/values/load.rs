use super::language::Language;
use super::machine::Machine;
use crate::graph::{Base, Constant, Link, Meaning, Nothing, Place, Row};
use crate::value::{Atom, Content, Kinds, Value};

impl<L: Language> Machine<'_, '_, L> {
    pub(super) fn load(&mut self, place: &Place<Nothing>, row: &Row) -> Value {
        let can_refuse = row.meaning == Meaning::Copy && row.can_throw;
        let base = self.base(&place.base);
        let mut value = self.dereference(base);
        if matches!(&place.base, Base::Global(name) if can_refuse && self.values.language.is_typed_global(name)) {
            value = self.present(value);
        }
        for link in &place.links {
            let (owner, mut field, mut is_typed) = (value.content.clone(), None, false);
            if row.meaning == Meaning::Change {
                self.check_container(&owner, link);
            }
            let raw = match link {
                Link::Index(key) => {
                    let key = self.index_key(&value.content, key);
                    self.run_accessor(&value);

                    self.raw_index(&value, key.as_ref())
                }
                Link::Field(key) => {
                    let key = self.key(key);
                    is_typed = can_refuse && self.values.is_typed(&value.content, key.as_ref());
                    field = key;

                    self.raw_field(&value, field.as_ref())
                }
                Link::Append => {
                    self.raise_unknown(Content::any_of(Kinds::OBJECT));

                    self.settle(Value::new(Content::any()))
                }
            };
            value = self.dereference(raw);
            value = self.values.read_as_typed(&owner, field.as_ref(), value);
            if is_typed {
                value = self.present(value);
            }
        }

        value
    }

    pub(super) fn peek(&mut self, place: &Place<Nothing>) -> Value {
        let base = self.base(&place.base);
        let mut value = self.dereference(base);
        for link in &place.links {
            let (owner, mut field) = (value.content.clone(), None);
            let raw = match link {
                Link::Index(key) => {
                    let key = self.key(key);

                    self.raw_index(&value, key.as_ref())
                }
                Link::Field(key) => {
                    field = self.key(key);

                    self.raw_field(&value, field.as_ref())
                }
                Link::Append => self.settle(Value::constant(Constant::Absent)),
            };
            value = self.dereference(raw);
            value = self.values.read_as_typed(&owner, field.as_ref(), value);
        }

        value
    }

    fn present(&mut self, value: Value) -> Value {
        let (absent, content) = value.content.split(|atom| matches!(atom, Atom::Constant(Constant::Absent)));
        if !absent.is_nothing() {
            self.raise_unknown(Content::any_of(Kinds::OBJECT));
        }

        Value { content, ..value }
    }
}
