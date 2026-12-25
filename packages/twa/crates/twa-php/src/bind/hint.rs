use super::{Bind, Made};
use crate::declaration::Type;
use twa_ir::graph::FunctionId;

impl Bind<'_> {
    pub fn parameter_hint(&self, function: FunctionId, position: usize) -> Option<Type> {
        let (function, scope) = match self.made.get(function) {
            None => (function, None),
            Some(Made::Scoped { function, scope, .. }) => (function, Some(scope)),
            Some(Made::Outside(function)) => return self.parameter_hint(function, position),
            Some(_) => return None,
        };
        let hint = self.index.routine(function).signature.parameters.get(position)?.hint.clone()?;

        Some(scope.map_or_else(|| hint.clone(), |scope| scope.hint(&hint)))
    }
}
