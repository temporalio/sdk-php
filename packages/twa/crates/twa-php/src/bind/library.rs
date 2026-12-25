use super::{Bind, Steps};
use crate::index::class::{Class, Method};
use crate::index::package::Package;
use twa_ir::effect::Effect;
use twa_ir::graph::{Name, Operand, Row};
use twa_ir::value::Content;

pub type Named = Vec<(Name, Operand)>;

pub struct Request<'a> {
    pub bind: &'a Bind<'a>,
    pub class: Option<&'a Class>,
    pub name: &'a str,
    pub method: Option<&'a Method>,
    pub receiver: Option<Operand>,
    pub arguments: Vec<Operand>,
    pub named: Named,
}

pub trait Library {
    fn owner<'c>(&self, class: &'c Class, method: &str) -> Option<&'c Class>;

    fn reads(&self, _package: &Package) -> bool {
        true
    }

    fn has_function(&self, name: &str) -> bool;

    fn call(&self, request: &Request<'_>, steps: &mut Steps<'_>) -> Operand;

    fn effect(&self, row: &Row, operands: &[Content]) -> Option<Effect>;

    fn is_apart(&self, row: &Row) -> bool;

    fn is_stub(&self, class: &str) -> bool;
}
