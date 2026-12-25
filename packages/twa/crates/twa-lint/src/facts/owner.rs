use super::Facts;
use twa_ir::engine::ContextId;
use twa_ir::graph::Name;
use twa_php::index::source::Origin;

const SDK: &str = "temporal/sdk";
const PACKAGES: &str = "vendor/";

pub enum Owner {
    Project(Name),
    Package,
    Sdk,
    Made,
}

impl Facts<'_> {
    pub fn owner(&self, context: ContextId) -> Owner {
        let function = self.bind.source(self.bound.routine(context).key.function);
        let Some(unit) = self.bind.index.unit_with(function) else { return Owner::Made };
        match &unit.origin {
            Origin::Project => Owner::Project(unit.path.clone()),
            Origin::Package(package) if &*package.name != SDK => Owner::Package,
            Origin::Library if unit.path.strip_prefix(PACKAGES).is_some_and(|path| !path.starts_with(SDK)) => Owner::Package,
            Origin::Package(_) | Origin::Library | Origin::Php => Owner::Sdk,
        }
    }

    pub fn is_in_a_package(&self, context: ContextId) -> bool {
        matches!(self.owner(context), Owner::Package)
    }
}
