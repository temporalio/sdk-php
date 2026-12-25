use super::given::Given;
use super::operation::Operation;
use super::register::handler::Handler;
use crate::sdk::takes::Take;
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
    pub state: Option<(&'static str, &'static str)>,
    pub condition: Option<&'static str>,
    pub compared: Option<&'static [usize]>,
    pub operation: Option<fn(&[Content]) -> Operation>,
    pub detail: Option<&'static str>,
    pub handler: Option<Handler>,
}

#[derive(Clone, Copy)]
pub enum Form {
    Command(fn(&Given) -> String),
    Value(fn(&Given) -> String),
    Object { class: &'static str, fields: &'static [&'static str] },
    Taken,
    Assumed,
    Main,
}

impl Form {
    pub fn is_operation(&self) -> bool {
        matches!(self, Self::Command(_) | Self::Main)
    }
}

impl Method {
    pub(super) const fn new(name: &'static str, effect: fn(&[Content]) -> Effect, form: Form) -> Self {
        Self {
            name,
            effect,
            form,
            awaits: false,
            takes: None,
            gives: None,
            fold: None,
            state: None,
            condition: None,
            compared: None,
            operation: None,
            detail: None,
            handler: None,
        }
    }

    pub(super) const fn unknown(name: &'static str, effect: fn(&[Content]) -> Effect) -> Self {
        Self::new(name, effect, Form::Value(|_| "Opaque".into()))
    }

    pub(super) const fn object(name: &'static str, class: &'static str, fields: &'static [&'static str], takes: fn() -> Vec<Take>) -> Self {
        Self { takes: Some(takes), ..Self::new(name, |_| super::effects::nothing(), Form::Object { class, fields }) }
    }

    pub(super) const fn taken(name: &'static str, takes: fn() -> Vec<Take>) -> Self {
        Self { takes: Some(takes), ..Self::new(name, |_| super::effects::anything(), Form::Taken) }
    }

    pub(super) const fn compares(self, compared: &'static [usize]) -> Self {
        Self { compared: Some(compared), ..self }
    }

    pub(super) const fn takes(self, takes: fn() -> Vec<Take>) -> Self {
        Self { takes: Some(takes), ..self }
    }
}
