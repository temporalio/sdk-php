use super::callees::{Callee, Callees, Member, OwnerOfCaller, Wanted};
use super::classes::{Classes, OBJECT_FALLBACK};
use mago_codex::metadata::class_like::ClassLikeMetadata;
use mago_word::Word;

impl<'c> Classes<'c> {
    pub fn wanted(&self, wanted: &Wanted, class: &'c ClassLikeMetadata) -> Option<Callees> {
        let around = self.find(wanted.around.as_bytes())?;
        let user = if around.kind.is_trait() {
            self.user_of(around.name, class)
        } else {
            Some(around)
        };
        let owner = match wanted.owner {
            OwnerOfCaller::Static => class,
            OwnerOfCaller::UserOfTrait => user?,
            OwnerOfCaller::ParentOfUser => self.find(user?.direct_parent_class?.as_bytes())?,
        };
        let found = match wanted.member {
            Member::Constructor => return Some(self.constructor(owner)),
            Member::Method(name) => user
                .and_then(|user| self.private_of(user, name))
                .or_else(|| self.method_or_fallback(owner, name, OBJECT_FALLBACK))
                .ok_or(name),
            Member::StaticMethod(name) => self
                .method_or_fallback(owner, name, self.static_fallback(owner))
                .ok_or(name),
        };
        let found = found.map(|method| Callee::ForClassOfCaller(method).into());
        let found = found.or_else(|name| self.absent(owner, name));
        Some(found.unwrap_or_else(Callees::unknown))
    }

    fn user_of(&self, used: Word, class: &'c ClassLikeMetadata) -> Option<&'c ClassLikeMetadata> {
        let parent =
            |class: &&'c ClassLikeMetadata| self.find(class.direct_parent_class?.as_bytes());
        let mut users = std::iter::successors(Some(class), parent)
            .filter(|class| self.uses_directly(class, used));
        users.next().filter(|_| users.next().is_none())
    }

    fn uses_directly(&self, class: &ClassLikeMetadata, used: Word) -> bool {
        let traits = class.direct_trait_names();
        let mut traits = traits.filter_map(|name| self.find(name.as_bytes()));
        traits.any(|class| class.name == used || class.used_traits.contains(&used))
    }
}
