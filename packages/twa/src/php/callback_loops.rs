#[derive(Clone, Copy)]
pub enum Given {
    Element,
    Key,
    ElementAndKey,
    CarryAndElement,
}

#[derive(Clone, Copy)]
pub enum Gives {
    Results,
    Subset,
    Carry,
    Nothing,
}

pub struct CallbackLoop {
    pub name: &'static str,
    pub given: Given,
    pub gives: Gives,
}

const LOOPS: [CallbackLoop; 6] = [
    CallbackLoop { name: "array_map", given: Given::Element, gives: Gives::Results },
    CallbackLoop { name: "array_filter", given: Given::Element, gives: Gives::Subset },
    CallbackLoop { name: "array_filter_by_key", given: Given::Key, gives: Gives::Subset },
    CallbackLoop { name: "array_filter_by_both", given: Given::ElementAndKey, gives: Gives::Subset },
    CallbackLoop { name: "array_reduce", given: Given::CarryAndElement, gives: Gives::Carry },
    CallbackLoop { name: "array_walk", given: Given::ElementAndKey, gives: Gives::Nothing },
];

impl CallbackLoop {
    pub fn arity(&self) -> usize {
        match self.given {
            Given::Element | Given::Key => 1,
            Given::ElementAndKey | Given::CarryAndElement => 2,
        }
    }

    pub fn element(&self) -> Option<usize> {
        match self.given {
            Given::Element | Given::ElementAndKey => Some(0),
            Given::CarryAndElement => Some(1),
            Given::Key => None,
        }
    }
}

pub(super) fn callback_loop(name: &str) -> Option<&'static CallbackLoop> {
    LOOPS.iter().find(|row| row.name == name)
}

pub fn callback_loops() -> impl Iterator<Item = &'static CallbackLoop> {
    LOOPS.iter()
}
