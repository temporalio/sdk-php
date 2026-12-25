use super::method::{Form, Method};
use super::table::row;
use super::takes::{Take, Taken};
use twa_ir::graph::Operand;
use twa_php::bind::{Bind, Steps};

pub fn resolve(method: &Method, takes: Option<Vec<Take>>, given: &[Operand], bind: &Bind<'_>, steps: &mut Steps<'_>) -> Operand {
    let mut taken = Taken { bind, given, steps };
    let own = || method.takes.map(|takes| takes());
    let takes = takes.or_else(own).unwrap_or_else(|| (0..given.len()).map(Take::Parameter).collect());
    let mut operands: Vec<_> = takes.iter().map(|take| taken.operand(take)).collect();
    let result = match method.form {
        Form::Taken => operands.pop().unwrap_or(Operand::NULL),
        Form::Object { class, fields } => taken.object(class, fields.iter().map(|field| (*field).into()).zip(operands).collect()),
        Form::Command(_) | Form::Value(_) | Form::Assumed | Form::Main => taken.compute(&row(method.name).expect("a row of the table"), operands),
    };

    method.gives.map_or(result, |position| taken.operand(&Take::Parameter(position)))
}
