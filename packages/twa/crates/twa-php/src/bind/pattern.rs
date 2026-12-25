use super::{Bind, Steps};
use crate::language::{self, Mode};
use crate::late::{Called, Callee};
use twa_ir::graph::{Argument, Instruction, Key, Link, Operand, Place};
use twa_ir::value::Value;

impl Bind<'_> {
    pub(super) fn each_pattern(&self, name: &str, arguments: &[Operand], steps: &mut Steps<'_>) -> Option<Operand> {
        let ("preg_replace_callback_array", [callbacks, subject]) = (name, arguments) else { return None };
        let content = steps.content(callbacks);
        let pattern =
            |(key, callback): (&Key, &Value)| if let Key::Text(pattern) = key { Some((Operand::text(pattern), callback.content.clone())) } else { None };
        let patterns: Vec<_> = content.array()?.items().map(pattern).collect::<Option<_>>()?;
        if language::exact_count(&content) != i64::try_from(patterns.len()).ok() {
            return None;
        }
        let mut result = subject.clone();
        for (pattern, content) in patterns {
            let place = Place::value(callbacks.clone()).with(Link::Index(pattern.clone()));
            let callback = steps.emit(Instruction::Load(place, Mode::Value.row()));
            steps.learn(&callback, content);
            let arguments = [pattern, callback, result].into_iter().map(Argument::Value).collect();
            let callee = Callee::Function(vec!["preg_replace_callback".into()]);
            result = self.call(&Called { callee, arguments, places: vec![], fixed: vec![0, 1, 2], is_weak: false }, steps);
        }

        Some(result)
    }
}
