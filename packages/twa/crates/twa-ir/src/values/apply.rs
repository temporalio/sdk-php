use super::heap::Later;
use super::language::Language;
use super::machine::Machine;
use super::table::Fact;
use super::writes::Writes;
use crate::effect::{self, Effect, Outcome};
use crate::value::{Atom, Content, Origins, Source, Value};

impl<L: Language> Machine<'_, '_, L> {
    pub(super) fn run_accessor(&mut self, value: &Value) {
        if value.content.has_objects() {
            self.foreign_writes += 1;
            self.apply(&Effect::unknown(Content::any()), vec![value.clone()]);
        }
    }

    pub(super) fn apply(&mut self, effect: &Effect, given: Vec<Value>) -> Option<Value> {
        let is_writer = effect.writes == effect::Writes::Given;
        if let (effect::Writes::First, Some(first)) = (effect.writes, given.first()) {
            self.change_fields(first);
        }
        if is_writer {
            self.escape(given);
        } else if effect.calls {
            let started = self.start_callables(given);
            let place = (self.context, self.site);
            self.values.record.calls.entry(place).or_default().extend(started.targets.iter().copied());
            self.values.record.defaults.entry(place).or_default().extend(started.defaults.iter().copied());
            for context in started.targets.into_iter().chain(started.defaults) {
                self.work.read(Fact::Raised(context));
                if let Some(raised) = self.values.contexts.get(context).raised.clone() {
                    self.raise(&raised);
                }
            }
        }
        if is_writer || effect.calls {
            self.write(&Writes { reaches_outside: true, ..Writes::default() });
        }
        let origins = Origins::from(Source::Step(self.site));
        let raised = effect.throws.content().map(|content| Value { origins: origins.clone(), ..Value::new(content) });
        let result = match &effect.result {
            Outcome::Value(content) => {
                raised.iter().for_each(|raised| self.raise(raised));

                Value { origins, ..Value::new(content.clone()) }
            }
            Outcome::Later { class, value } => {
                let site = self.site;
                self.start_object(Some(class.clone()), []);
                self.values.heap.later.insert(site, Later { value: Value { origins, ..Value::new(value.clone()) }, raised });

                Value::new(Content::atom(Atom::Object(site, class.clone())))
            }
        };

        effect.returns.then(|| self.settle(result))
    }

    fn change_fields(&mut self, owner: &Value) {
        for atom in owner.content.atoms() {
            let Some(site) = atom.place() else { continue };
            self.work.read(Fact::Object(site));
            let names: Vec<_> = self.values.heap.objects.get(&site).into_iter().flat_map(|object| object.fields.keys()).cloned().collect();
            let pointer = Value::new(Content::atom(atom.clone()));
            names.iter().for_each(|name| self.store_field(&pointer, Some(name), &Value::new(Content::any())));
        }
        let places = owner.content.atoms().iter().filter_map(Atom::place).map(|site| (site, None)).collect();
        self.write(&Writes { places, reaches_outside: self.values.is_outside(&owner.content), ..Writes::default() });
    }

    pub(super) fn write(&mut self, writes: &Writes) {
        self.values.kill(self.state, writes);
        if writes.reaches_outside {
            self.values.read_reach(self.state, self.work);
        }
        self.add_writes(writes);
    }
}
