use super::Facts;
use twa_ir::effect::Read;
use twa_ir::engine::ContextId;
use twa_ir::graph::Line;
use twa_ir::questions::touched;
use twa_php::bind::Global;
use twa_php::language::constant_read;

impl Facts<'_> {
    pub fn changed_globals(&self) -> Vec<(ContextId, Line, String)> {
        let changed = touched(&self.bound).into_iter().filter(|touched| touched.is_changed && !self.kept.has(&touched.name));

        changed.filter_map(|touched| Some((touched.context, touched.line, construct(&touched.name)?))).collect()
    }

    pub fn global_of_the_process(&self, name: &str) -> Option<String> {
        let is_of_the_process = match Global::of(name) {
            Some(Global::Constant(name)) => constant_read(&name) == Some(Read::Environment),
            Some(Global::Field { class, name: field }) => !self.changed.contains(name) && self.has_writer(&class, &field),
            Some(_) => false,
            None => true,
        };

        construct(name).filter(|_| is_of_the_process)
    }

    fn has_writer(&self, class: &str, field: &str) -> bool {
        let index = self.bind.index;

        index.class(class).is_ok_and(|class| index.has_writer(&class, field))
    }
}

pub(super) fn construct(name: &str) -> Option<String> {
    match Global::of(name) {
        Some(Global::Constant(name)) => Some(name.to_string()),
        Some(Global::File(_) | Global::ErrorHandler | Global::SavedErrorHandlers) => None,
        Some(Global::Field { class, name }) => Some(format!("{class}::${name}")),
        Some(Global::Variable { name, .. }) => Some(format!("static ${name}")),
        None if name.starts_with('_') => Some(format!("${name}")),
        None => Some(format!("global ${name}")),
    }
}
