use super::Index;
use super::class::Class;
use super::missing::Missing;
use crate::source::Function;
use std::rc::Rc;
use twa_ir::graph::FunctionId;

pub trait World {
    fn routine(&self, id: FunctionId) -> Rc<Function>;
    fn class(&self, name: &str) -> Result<Rc<Class>, Missing>;
}

impl World for Index {
    fn routine(&self, id: FunctionId) -> Rc<Function> {
        self.routine(id)
    }

    fn class(&self, name: &str) -> Result<Rc<Class>, Missing> {
        self.class(name)
    }
}
