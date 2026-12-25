use super::object::{Property, title};
use super::{Engine, Outcome};
use crate::value::{Cell, Value};
use std::cell::RefCell;
use std::rc::{Rc, Weak};

pub struct TypedCell {
    cell: Weak<RefCell<Value>>,
    property: Rc<Property>,
}

const HOLDERS: usize = 2;

impl Engine<'_> {
    pub fn hold_type(&mut self, cell: &Cell, property: &Rc<Property>) {
        if property.hint.is_none() {
            return;
        }
        self.typed.retain(|typed| typed.cell.strong_count() > 0);
        let is_known = |typed: &TypedCell| typed.cell.as_ptr() == Rc::as_ptr(cell) && Rc::ptr_eq(&typed.property, property);
        if !self.typed.iter().any(is_known) {
            self.typed.push(TypedCell { cell: Rc::downgrade(cell), property: property.clone() });
        }
    }

    pub fn holder_without_arrays(&self, cell: &Cell) -> Option<Rc<Property>> {
        let is_own = |typed: &&TypedCell| typed.cell.as_ptr() == Rc::as_ptr(cell) && typed.cell.strong_count() > HOLDERS;

        self.typed.iter().filter(is_own).find(|typed| typed.property.refuses_array()).map(|typed| typed.property.clone())
    }

    pub fn assign_cell(&mut self, cell: &Cell, mut value: Value) -> Outcome<Value> {
        let holders = self.typed.iter().filter(|typed| typed.cell.as_ptr() == Rc::as_ptr(cell) && typed.cell.strong_count() > HOLDERS);
        let holders: Vec<_> = holders.map(|typed| typed.property.clone()).collect();
        let count = holders.len();
        for property in holders {
            let Some(hint) = &property.hint else { continue };
            let scope = self.classes_by_id.get(&property.scope).cloned();
            if self.is_of(&value, hint, scope.as_ref(), None)? {
                continue;
            }
            if count > 1 || matches!(value, Value::Object(_) | Value::Float(_)) {
                return Err(self.unknown("Assignment", "a conversion for a reference to a property with a type"));
            }
            let name = value.value_name();
            value = match self.fitting(value, hint, property.scope, self.is_strict_now())? {
                Some(value) => value,
                None => {
                    let owner = title(&property.owner);

                    return Err(self.type_error(format!("Cannot assign {name} to reference held by property {owner}::${} of type {hint}", property.name)));
                }
            };
        }
        let old = cell.replace(value.clone());
        drop(old);

        Ok(value)
    }
}
