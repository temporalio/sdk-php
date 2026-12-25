use super::{Bind, content};
use crate::declaration::ClassKind;
use crate::index::class::{Class, Property};
use crate::index::value::Value;
use twa_ir::graph::{Constant, Key};
use twa_ir::value::Content;

const VALUE: &[u8] = b"value";

impl Bind<'_> {
    pub(super) fn declared_field(&self, class: &str, field: &Key) -> Content {
        let Key::Text(name) = field else { return Content::any_or_absent() };
        let Ok(class) = self.index.class(class) else { return Content::any_or_absent() };
        if class.declaration.kind == ClassKind::Enum
            && let Some(known) = self.case_content(&class, name)
        {
            return known;
        }
        let Ok(name) = std::str::from_utf8(name) else { return Content::any_or_absent() };
        let Some(property) = class.instance_property(name) else { return Content::any_or_absent() };
        let mut known = content(property.hint.as_ref().map(|hint| property.scope.hint(hint)).as_ref());
        let has_start = property.default.is_some() || property.hint.is_none();
        if !has_start || self.can_be_removed(property) {
            known.join(&Content::constant(Constant::Absent), &mut vec![]);
        }

        known
    }

    pub(super) fn can_be_removed(&self, property: &Property) -> bool {
        !property.flags.is_readonly && self.index.is_removed(&property.name)
    }

    pub(super) fn field_without_a_value(&self, class: &str) -> Content {
        let is_magic = self.index.class(class).is_ok_and(|class| !matches!(class.method("__get"), Ok(None)));

        if is_magic { Content::any_or_absent() } else { Content::constant(Constant::Absent) }
    }

    pub(super) fn has_typed_field(&self, class: &str, field: &Key) -> bool {
        let Key::Text(name) = field else { return false };
        let (Ok(class), Ok(name)) = (self.index.class(class), std::str::from_utf8(name)) else { return false };

        class.instance_property(name).is_some_and(|property| property.hint.is_some())
    }

    fn case_content(&self, class: &Class, field: &[u8]) -> Option<Content> {
        let mut all = Content::default();
        for case in class.constants.values().filter(|constant| constant.is_case) {
            let Value::Constant(value) = self.index.case_field(class.name(), &case.name, field) else {
                return (field == VALUE).then(|| content(class.declaration.backing.as_ref()));
            };
            all.join(&Content::constant(value), &mut vec![]);
        }

        Some(all)
    }
}
