use super::effects::{anything, nothing};
use super::operation::Operation;
use super::register::handler::Handler;
use super::takes::Take;
use twa_ir::effect::Effect;
use twa_ir::graph::Fold;
use twa_ir::value::Content;

pub struct Method {
    pub name: &'static str,
    pub effect: fn(&[Content]) -> Effect,
    pub form: Form,
    pub awaits: bool,
    pub takes: Option<fn() -> Vec<Take>>,
    pub gives: Option<usize>,
    pub fold: Option<Fold>,
    pub compared: Option<&'static [usize]>,
    pub operation: Option<fn(&[Content]) -> Operation>,
    pub handler: Option<Handler>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Command,
    Value,
    Object { class: &'static str, fields: &'static [&'static str] },
    Taken,
}

impl Method {
    pub(super) const fn command(name: &'static str, effect: fn(&[Content]) -> Effect) -> Self {
        Self::new(name, effect, Form::Command)
    }

    pub(super) const fn value(name: &'static str, effect: fn(&[Content]) -> Effect) -> Self {
        Self::new(name, effect, Form::Value)
    }

    pub(super) const fn object(name: &'static str, class: &'static str, fields: &'static [&'static str], takes: fn() -> Vec<Take>) -> Self {
        Self::new(name, |_| nothing(), Form::Object { class, fields }).takes(takes)
    }

    pub(super) const fn taken(name: &'static str, takes: fn() -> Vec<Take>) -> Self {
        Self::new(name, |_| anything(), Form::Taken).takes(takes)
    }

    pub(super) const fn compares(self, compared: &'static [usize]) -> Self {
        Self { compared: Some(compared), ..self }
    }

    pub(super) const fn takes(self, takes: fn() -> Vec<Take>) -> Self {
        Self { takes: Some(takes), ..self }
    }

    const fn new(name: &'static str, effect: fn(&[Content]) -> Effect, form: Form) -> Self {
        Self { name, effect, form, awaits: false, takes: None, gives: None, fold: None, compared: None, operation: None, handler: None }
    }
}
