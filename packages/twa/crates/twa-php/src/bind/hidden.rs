mod functions;
mod iteration;
mod operators;
mod receivers;
mod unread;

use super::Bind;
use crate::index::class::Method;
use crate::language::{Operator, function_of, is_known_class};
use std::rc::Rc;
use twa_ir::graph::{FunctionId, Name, Row};
use twa_ir::value::{Atom, Content};
use twa_ir::values::{Gives, HiddenCall, Taken};

pub(super) const AS_TEXT: &str = "__toString";

impl Bind<'_> {
    pub(super) fn hidden_calls(&self, row: &Row, operands: &[Content]) -> Vec<HiddenCall> {
        match (Operator::of(row), function_of(row)) {
            (Some(operator), _) => self.hidden_in_operator(operator, operands),
            (None, Some((function, _))) if !function.is_of_library() => self.hidden_in_function(function, operands),
            _ => vec![],
        }
    }

    fn hidden(&self, operand: usize, operands: &[Content], method: &str, gives: Gives) -> Option<HiddenCall> {
        let content = operands.get(operand)?;
        let (targets, is_certain) = self.hidden_targets(content, method)?;
        let is_whole = gives != Gives::Result || content.keep(|part| !part.has_objects()).is_nothing();

        Some(HiddenCall { operand, is_of_items: false, targets, arguments: vec![], gives, is_certain: is_certain && is_whole })
    }

    fn hidden_in_items(&self, operand: usize, operands: &[Content], method: &str) -> Option<HiddenCall> {
        let items = operands.get(operand)?.array()?.get(None, &mut vec![]).content;
        let (targets, _) = self.hidden_targets(&items, method)?;

        Some(HiddenCall { operand, is_of_items: true, targets, arguments: vec![], gives: Gives::Nothing, is_certain: false })
    }

    fn hidden_targets(&self, content: &Content, method: &str) -> Option<(Vec<(Name, FunctionId)>, bool)> {
        if !content.has_objects() {
            return None;
        }
        let classes = self.possible_classes(content);
        let targets: Vec<_> = classes.iter().filter_map(|class| Some((class.clone(), self.hidden_method(class, method)?))).collect();
        let is_plain = |atom: &Atom| atom.is_constant() || matches!(atom, Atom::Object(..));
        let is_known = !Content::any_of(content.kinds()).has_objects() && content.atoms().iter().all(is_plain);

        (!targets.is_empty()).then(|| (targets.clone(), is_known && targets.len() == classes.len()))
    }

    pub(super) fn hidden_method(&self, class: &Name, method: &str) -> Option<FunctionId> {
        self.project_method(class, method).filter(|found| !found.flags.is_static).map(|found| self.scoped(&found, class))
    }

    pub(super) fn project_method(&self, class: &str, method: &str) -> Option<Rc<Method>> {
        let class = self.index.class(class).ok()?;
        let found = class.method(method).ok()??;
        let is_native = is_known_class(&found.scope.class) || self.is_of_library(&class, method);

        (!is_native && !found.flags.is_abstract).then_some(found)
    }
}

fn with(call: Option<HiddenCall>, arguments: &[Taken]) -> Option<HiddenCall> {
    call.map(|call| HiddenCall { arguments: arguments.to_vec(), ..call })
}
