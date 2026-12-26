use super::Reader;
use crate::flow::{Action, Argument, Element, Step, Value, Write};
use crate::php::callees::Callees;
use crate::php::types::atoms;
use mago_codex::ttype::atomic::TAtomic;

pub struct Shared {
    pub position: usize,
    pub value: Value,
}

impl Reader<'_, '_, '_> {
    pub(super) fn after_references(
        &mut self,
        line: u32,
        target: &Callees,
        shared: Vec<Shared>,
        arguments: &[Argument],
    ) -> Vec<Step> {
        let mut steps = vec![];
        for shared in shared {
            let Some(name) = shared.value.root().cloned() else {
                continue;
            };
            self.forget_the_error(&name);
            let value = if self.keeps_the_items(target, shared.position) {
                let others = arguments.iter();
                let others = others.filter(|other| other.position as usize != shared.position);
                let others = others.map(|other| other.value.clone());
                let items = Element::Each(shared.value.clone());
                Value::List(std::iter::once(items).chain(others).collect())
            } else {
                Value::NotKnown
            };
            let adds = matches!(shared.value, Value::Item(_));
            let action = Action::Write(Write { name, value, adds });
            steps.push(Step { line, action });
        }
        steps
    }

    fn keeps_the_items(&self, target: &Callees, position: usize) -> bool {
        let Some(function) = target.first() else {
            return false;
        };
        let is_native = self.body.classes.functions.row(function).place.is_none();
        let parameter = self.body.parameters(target).get(position);
        let declared = parameter.and_then(|parameter| parameter.type_declaration_metadata.as_ref());
        let kinds = declared.map(|declared| atoms(&declared.type_union));
        let is_a_list = |atomic: &&TAtomic| matches!(atomic, TAtomic::Array(_));
        is_native && kinds.is_some_and(|kinds| !kinds.is_empty() && kinds.iter().all(is_a_list))
    }
}
