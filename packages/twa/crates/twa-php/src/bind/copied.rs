use super::target::functions;
use super::{Bind, Made, Steps};
use crate::declaration::Type;
use twa_ir::graph::{Argument, FunctionId};

impl Bind<'_> {
    pub(super) fn copied(&self, function: FunctionId, arguments: &[Argument], steps: &Steps<'_>) -> FunctionId {
        let function = self.left_out(function, steps);
        let Some(Made::Scoped { function: source, scope, called, given: None }) = self.made.get(function) else { return function };
        let signature = self.index.routine(source).signature.clone();
        let is_callable = |position: usize| signature.parameters.get(position).and_then(|parameter| parameter.hint.as_ref()).is_some_and(Type::is_callable);
        let given = arguments.iter().enumerate().find_map(|(position, argument)| match argument {
            Argument::Value(value) if is_callable(position) => match functions(&steps.content(value))[..] {
                [given] if !matches!(self.made.get(given), Some(Made::Scoped { given: Some(_), .. })) => Some(given),
                _ => None,
            },
            _ => None,
        });

        if given.is_some() { self.add(Made::Scoped { function: source, scope, called, given }) } else { function }
    }
}
