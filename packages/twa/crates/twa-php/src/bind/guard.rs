use super::Bind;
use super::fit::Fits;
use super::global::Global;
use crate::declaration::Type;
use twa_ir::graph::{Constant, Key};
use twa_ir::value::Content;
use twa_ir::values::Guard;

impl Bind<'_> {
    pub(super) fn is_kept(&self, guard: &Guard, value: &Content) -> bool {
        let hint = match guard {
            Guard::Field(class, field) => self.field_hint(class, field),
            Guard::Global(name) => match Global::of(name) {
                Some(Global::Field { class, name }) => self.static_hint(&class, &name),
                _ => None,
            },
            Guard::Outside => None,
        };

        hint.is_none_or(|hint| self.fitted(value, &hint, true).is_same())
    }

    pub(super) fn admitted_content(&self, class: &str, field: &Key, value: &Content) -> Content {
        let Some(hint) = self.field_hint(class, field) else { return value.clone() };
        let own = value.without(&Constant::Absent).keep(|part| self.fits(part, &hint) != Fits::Never);
        let mut admitted = self.fitted(&own, &hint, true).content;
        if value.has(&Constant::Absent) {
            admitted.join(&Content::constant(Constant::Absent), &mut vec![]);
        }

        admitted
    }

    fn field_hint(&self, class: &str, field: &Key) -> Option<Type> {
        let Key::Text(name) = field else { return None };
        let property = self.index.class(class).ok()?.instance_property(std::str::from_utf8(name).ok()?)?.clone();

        Some(property.scope.hint(property.hint.as_ref()?))
    }

    fn static_hint(&self, class: &str, name: &str) -> Option<Type> {
        let property = self.index.class(class).ok()?.properties.get(name)?.clone();

        Some(property.scope.hint(property.hint.as_ref()?))
    }
}
