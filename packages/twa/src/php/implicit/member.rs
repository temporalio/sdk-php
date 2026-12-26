use crate::php::classes::Classes;
use mago_codex::metadata::class_like::ClassLikeMetadata;
use mago_codex::metadata::property::PropertyMetadata;
use mago_codex::visibility::Visibility;
use mago_word::Word;

impl<'c> Classes<'c> {
    pub fn visible_property(
        &self,
        class: &'c ClassLikeMetadata,
        name: Word,
        around: Option<&'c ClassLikeMetadata>,
    ) -> Option<&'c PropertyMetadata> {
        let is_a = |class: &ClassLikeMetadata, parent: &ClassLikeMetadata| {
            let codebase = self.codebase;
            codebase.is_instance_of(class.name.as_bytes(), parent.name.as_bytes())
        };
        let own = around.filter(|around| is_a(class, around));
        let own = own.and_then(|around| around.properties.get(&name));
        if let Some(property) = own.filter(|property| property.read_visibility.is_private()) {
            return Some(property);
        }
        let owner = class.declaring_property_ids.get(&name)?;
        let owner = self.find(owner.as_bytes())?;
        let property = owner.properties.get(&name)?;
        let is_visible = match property.read_visibility {
            Visibility::Public => true,
            Visibility::Protected => {
                around.is_some_and(|around| is_a(around, owner) || is_a(owner, around))
            }
            Visibility::Private => around.is_some_and(|around| around.name == owner.name),
        };
        (is_visible && !property.flags.is_static()).then_some(property)
    }
}
