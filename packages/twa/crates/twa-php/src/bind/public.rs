use super::Bind;
use super::here::Here;
use super::target::CONSTRUCTOR;
use crate::index::class::Method;
use std::collections::BTreeSet;
use twa_ir::graph::FunctionId;

impl Bind<'_> {
    pub(super) fn public_methods(&self, class: &str) -> Vec<FunctionId> {
        if let Some(known) = self.public.borrow().get(class) {
            return known.clone();
        }
        let constructor =
            self.index.class(class).ok().and_then(|class| class.method(CONSTRUCTOR).ok().flatten().map(|method| self.scoped(&method, class.name())));
        let methods = self.methods(class, &Here::default()).into_iter().map(|(_, function)| function);
        let methods: Vec<_> = methods.filter(|function| Some(*function) != constructor).collect();
        self.public.borrow_mut().insert(class.into(), methods.clone());

        methods
    }

    pub(super) fn methods(&self, class: &str, here: &Here) -> Vec<(bool, FunctionId)> {
        let Ok(class) = self.index.class(class) else { return vec![] };
        let parents = std::iter::successors(Some(&class), |class| class.parent.as_ref());
        let mut names: BTreeSet<&str> = BTreeSet::new();
        let new = parents.flat_map(|class| &class.methods).filter(|(name, _)| names.insert(name));
        let is_open = |method: &&Method| !method.flags.is_abstract && self.is_visible(method.flags.visibility, &method.scope, here);
        let has_body = |method: &&Method| !self.is_of_library(&class, &method.name) && self.outside(method.function).is_none();
        let own = new.map(|(_, method)| &**method).filter(is_open).filter(has_body);

        own.map(|method| (method.flags.is_static, self.scoped(method, class.name()))).collect()
    }
}
