use crate::sdk::internal::THROW;
use crate::sdk::{method, resolve};
use twa_ir::graph::{Name, Operand};
use twa_php::bind::{Bind, Steps};
use twa_php::index::class::Method;

pub fn ordered(bind: &Bind<'_>, method: &Method, given: &[Operand], named: &[(Name, Operand)], steps: &mut Steps<'_>) -> Result<Vec<Operand>, String> {
    if named.is_empty() {
        return Ok(given.to_vec());
    }
    let parameters = &method.signature.parameters;
    let count = given.len() + named.len();
    let title = format!("{}::{}()", method.declared_in, method.name);
    if count > parameters.len() {
        return Err(format!("Too many arguments passed to {title}: defined {}, got {count}.", parameters.len()));
    }
    let one = |(position, name): (usize, &Name)| {
        let own = named.iter().find(|(own, _)| own == name).map(|(_, value)| value);
        match (given.get(position), own) {
            (Some(_), Some(_)) => Err(format!("Parameter #{position} ${name} of {title} received two conflicting arguments - named and positional.")),
            (Some(value), None) | (None, Some(value)) => Ok(value.clone()),
            (None, None) => bind.default_operand(method, position, steps).ok_or_else(|| format!("Missing argument `{name}`.")),
        }
    };

    parameters.iter().map(|parameter| &parameter.name).enumerate().map(one).collect()
}

pub fn wrong_arguments(message: &str, bind: &Bind<'_>, steps: &mut Steps<'_>) -> Operand {
    let throw = method(THROW).expect("a row of the table");

    resolve(throw, None, &[Operand::text("Temporal\\Exception\\InvalidArgumentException"), Operand::text(message)], bind, steps)
}
