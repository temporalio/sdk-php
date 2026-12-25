use super::frame::{Arguments, Bound, Held};
use super::object::{Target, title};
use super::{Engine, Outcome};
use crate::value::{Name, Slot, Value};
use twa_php::declaration::Visibility;
use twa_php::language::Mode;

impl Engine<'_> {
    pub fn parent_hook(&mut self, name: &Name, is_set: bool) -> Outcome<Bound> {
        let activation = self.stack.last().cloned();
        let (this, scope) = activation.map_or((None, None), |activation| (activation.this.clone(), activation.scope.clone()));
        let Some(parent) = scope.and_then(|scope| scope.parent.clone()) else {
            return Err(self.error("Cannot use \"parent\" when current class scope has no parent"));
        };
        let title = title(&parent.name);
        let found = parent.properties.get(name).map(|position| parent.slots[*position].clone());
        let Some(property) = found.or_else(|| parent.statics.get(name).map(|found| found.property.clone())) else {
            return Err(self.error(format!("Undefined property {title}::${name}")));
        };
        if property.flags.visibility == Visibility::Private {
            return Err(self.error(format!("Cannot access private property {title}::${name}")));
        }
        let hook = if is_set { &property.set } else { &property.get };
        let late = this.as_ref().map(|this| this.class.clone());
        let target = match hook {
            Some(hook) if hook.flags.is_abstract => {
                return Err(self.error(format!("Cannot call abstract method {}::{}()", property.owner, hook.name)));
            }
            Some(hook) => Target::User(hook.clone()),
            None => Target::Property { owner: property.owner.clone(), name: name.clone(), is_set },
        };
        let scope = hook.as_ref().and_then(|hook| self.classes_by_id.get(&hook.scope?)).cloned();

        Ok(Bound { this, scope, late, ..Bound::plain(target) })
    }

    pub fn plain_property(&mut self, bound: &Bound, title: &str, name: &Name, is_set: bool, arguments: Arguments) -> Outcome<Held> {
        let Some(object) = &bound.this else { return Err(self.error("Using $this when not in object context")) };
        let given = arguments.positional.len() + arguments.named.len();
        let (kind, expected) = if is_set { ("set", 1) } else { ("get", 0) };
        if given != expected {
            let plural = if expected == 1 { "" } else { "s" };

            return Err(self.throw("ArgumentCountError", format!("{title}::{kind}() expects exactly {expected} argument{plural}, {given} given")));
        }
        match arguments.positional.into_iter().flatten().next().as_ref().map(Slot::value) {
            Some(value) => self.assign_property(object, name, value).map(Held::Value),
            None => self.object_property(object, name, Mode::Value).map(|value: Value| Held::Value(value)),
        }
    }
}
