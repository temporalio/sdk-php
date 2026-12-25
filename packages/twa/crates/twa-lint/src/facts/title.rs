use super::Facts;
use twa_ir::engine::ContextId;
use twa_ir::graph::Name;

const MADE: char = '{';

impl Facts<'_> {
    pub fn title(&self, context: ContextId) -> Option<Name> {
        let own = self.bound.routine(context);
        let function = self.bind.source(own.key.function);
        let unit = self.bind.index.unit_with(function)?;
        let name = &own.routine.name;

        match unit.classes.iter().find(|class| class.methods.contains(&function)) {
            Some(class) => (!class.is_anonymous).then(|| format!("{}::{name}", class.name).into()),
            None => (!name.starts_with(MADE)).then(|| name.clone()),
        }
    }
}
