use super::Facts;
use twa_ir::graph::{Line, Name};
use twa_php::declaration::Type;
use twa_temporal::workflow::names_a_class;

pub struct Undeclared {
    pub file: Name,
    pub line: Line,
    pub method: Name,
    pub parameter: Name,
}

impl Facts<'_> {
    pub fn undeclared_input(&self) -> Vec<Undeclared> {
        let Some(constructor) = self.workflow.constructor.as_ref().filter(|_| self.workflow.has_initial) else { return vec![] };
        let Some(unit) = self.bind.index.unit_with(constructor.function) else { return vec![] };
        let declared = self.workflow.start.signature.parameters.len();
        let is_object = |hint: &Type| names_a_class(hint) && !matches!(hint, Type::Nullable(_));
        let lost = constructor.signature.parameters.iter().skip(declared).filter(|own| !own.is_optional && own.hint.as_ref().is_some_and(is_object));
        let undeclared =
            |parameter: Name| Undeclared { file: unit.path.clone(), line: constructor.signature.line, method: constructor.name.clone(), parameter };

        lost.map(|own| undeclared(own.name.clone())).collect()
    }
}
