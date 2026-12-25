use super::Index;
use super::class::Class;
use std::rc::Rc;
use twa_ir::graph::Name;

impl Index {
    pub fn below(&self, name: &Name) -> Rc<[Name]> {
        if let Some(known) = self.below.borrow().get(name) {
            return known.clone();
        }
        let is_below = |below: Rc<Class>| !below.declaration.flags.is_abstract && !below.is_named(name) && self.is_a(&below, name) == Ok(true);
        let found: Rc<[Name]> = self.project_classes().into_iter().filter(|below| self.class(below).is_ok_and(is_below)).map(Name::from).collect();
        self.below.borrow_mut().insert(name.clone(), found.clone());

        found
    }
}
