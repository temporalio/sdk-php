use super::Finding;
use crate::workflow::{Workflow, names_a_class};
use twa_php::declaration::Type;
use twa_php::index::Index;

const REASON: &str = "undeclared input";
const MESSAGE: &str = "The workflow method does not declare it, thus the SDK decodes it without a type. Declare the parameter in the workflow method too.";

pub(super) fn found(index: &Index, workflow: &Workflow) -> Vec<Finding> {
    let Some(constructor) = workflow.constructor.as_ref().filter(|_| workflow.has_initial) else { return vec![] };
    let Some(unit) = index.unit_with(constructor.function) else { return vec![] };
    let declared = workflow.start.signature.parameters.len();
    let is_object = |hint: &Type| names_a_class(hint) && !matches!(hint, Type::Nullable(_));
    let lost = constructor.signature.parameters.iter().skip(declared).filter(|own| !own.is_optional && own.hint.as_ref().is_some_and(is_object));
    let finding = |construct| Finding {
        construct,
        reason: REASON,
        message: MESSAGE,
        file: unit.path.clone(),
        line: constructor.signature.line,
        chain: vec![constructor.name.clone()],
        unknown: None,
    };

    lost.map(|parameter| finding(format!("${}", parameter.name))).collect()
}
