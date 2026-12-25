use super::global::Global;
use super::reach::Refused;
use super::{Bind, Steps};
use crate::index::class::Property;
use crate::late::{Base, ClassReference, LatePlace, Place};
use std::rc::Rc;
use twa_ir::graph::{self, Link, Nothing, Operand};

const NAME: &str = "a variable with a name that is not known";

impl Bind<'_> {
    pub(super) fn place(&self, place: &Place, steps: &mut Steps<'_>) -> Result<graph::Place<Nothing>, Refused> {
        let mut links = place.links.clone();
        let base = match &place.base {
            Base::Slot(slot) => graph::Base::Slot(*slot),
            Base::Global(name) => graph::Base::Global(name.clone()),
            Base::Value(value) => graph::Base::Value(value.clone()),
            Base::Late(LatePlace::Globals) => match links.first() {
                Some(Link::Index(name)) => {
                    let base = graph::Base::Global(steps.text(name).ok_or_else(|| Refused::names(NAME))?);
                    links.remove(0);

                    base
                }
                _ => return Err(Refused::names("the array of all global variables")),
            },
            Base::Late(late) => self.late_place(late, steps)?,
        };

        Ok(graph::Place { base, links })
    }

    fn late_place(&self, place: &LatePlace, steps: &mut Steps<'_>) -> Result<graph::Base<Nothing>, Refused> {
        match place {
            LatePlace::Permanent(name) => match Global::of(name) {
                Some(Global::Variable { .. }) => Ok(graph::Base::Global(name.clone())),
                _ => Err(Refused::place("a static variable of a closure")),
            },
            LatePlace::Global(name) => steps.text(name).map(graph::Base::Global).ok_or_else(|| Refused::names(NAME)),
            LatePlace::ClassField { class, name } => {
                let property = self.static_property(class, name, steps).map_err(Refused::place)?;

                Ok(graph::Base::Global(Global::Field { class: property.scope.class.clone(), name: property.name.clone() }.name()))
            }
            LatePlace::NamedSlot(_) | LatePlace::Globals => Err(Refused::names(NAME)),
        }
    }

    pub(super) fn static_property(&self, class: &ClassReference, name: &Operand, steps: &Steps<'_>) -> Result<Rc<Property>, &'static str> {
        let name = steps.text(name).ok_or(NAME)?;
        let [class] = &self.referred(class, steps)[..] else { return Err("a static property of a class that is not known") };
        let class = self.index.class(class).map_err(|_| "a static property of a class that is not known")?;
        let property = class.properties.get(&name).filter(|property| property.flags.is_static).ok_or("a static property that is not declared")?;
        if !self.is_visible(property.flags.visibility, &property.scope, &self.here(steps)) {
            return Err("a static property that is not visible here");
        }

        Ok(property.clone())
    }
}
