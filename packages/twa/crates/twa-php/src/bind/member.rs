use super::Bind;
use super::here::Here;
use crate::declaration::Visibility;
use crate::index::class::{Class, Property};
use std::rc::Rc;

pub(super) enum Member {
    Own(Rc<Property>),
    Missing,
    Hidden,
}

impl Bind<'_> {
    pub(super) fn member(&self, class: &Class, name: &str, here: &Here) -> Member {
        if let Some(own) = self.private_member(class, name, here) {
            return Member::Own(own);
        }
        match class.properties.get(name) {
            None => Member::Missing,
            Some(property) if !property.flags.is_static && self.is_visible(property.flags.visibility, &property.scope, here) => Member::Own(property.clone()),
            Some(_) => Member::Hidden,
        }
    }

    fn private_member(&self, class: &Class, name: &str, here: &Here) -> Option<Rc<Property>> {
        let scope = &here.scope.as_ref()?.class;
        let own = self.index.class(scope).ok()?.properties.get(name)?.clone();
        let is_own = own.flags.visibility == Visibility::Private && !own.flags.is_static && own.scope.class == *scope;

        (is_own && twa_ir::value::Classes::is_a(self, class.name(), scope)).then_some(own)
    }
}
