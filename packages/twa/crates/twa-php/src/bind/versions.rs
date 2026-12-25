use super::Bind;
use crate::language::{self, Function};
use crate::versions::Versions;
use twa_ir::graph::Row;

impl Bind<'_> {
    pub(super) fn is_replaced(&self, function: Function) -> bool {
        (function.versions() & self.index.versions()).is_empty() && self.has_own(function)
    }

    pub(super) fn versions(&self, row: &Row) -> Versions {
        let versions = self.index.versions();

        match language::function_of(row) {
            Some((function, _)) if self.is_there(function) => versions & function.versions(),
            _ => versions,
        }
    }

    pub(super) fn is_there(&self, function: Function) -> bool {
        self.index.versions().without(function.versions()).is_empty() || self.has_own(function)
    }

    fn has_own(&self, function: Function) -> bool {
        self.index.function(function.name()).is_ok()
    }
}
