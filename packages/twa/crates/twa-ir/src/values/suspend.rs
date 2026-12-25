use super::language::Language;
use super::machine::Machine;
use super::table::Fact;
use super::writes::Writes;
use crate::graph::Site;
use crate::value::{Atom, Content, Kinds, Origins, Source, Value};

impl<L: Language> Machine<'_, '_, L> {
    pub(super) fn suspend(&mut self, value: &Value) -> Option<Value> {
        let mut result = None;
        let is_awaited = |atom: &Atom| match atom {
            Atom::Coroutine(_) => true,
            Atom::Object(site, _) => self.values.heap.later.contains_key(site),
            _ => false,
        };
        let (awaited, others) = value.content.split(is_awaited);
        if !others.is_nothing() {
            self.escape([value.clone()]);
        }
        self.write(&Writes { suspends: true, ..Writes::default() });
        for atom in awaited.atoms() {
            match atom {
                Atom::Coroutine(site) => self.finish_coroutine(*site, &mut result),
                Atom::Object(site, _) => self.finish_later(*site, &mut result),
                _ => {}
            }
        }
        if !others.is_nothing() {
            self.raise_unknown(Content::any_of(Kinds::OBJECT));
            self.add_result(&mut result, &Value { origins: Origins::from(Source::Step(self.site)), ..Value::new(Content::any()) });
        }

        result.map(|value| self.settle(value))
    }

    fn finish_coroutine(&mut self, site: Site, result: &mut Option<Value>) {
        self.work.read(Fact::Coroutine(site));
        for context in self.values.heap.coroutines.get(&site).cloned().unwrap_or_default() {
            self.finish_call(context, result);
        }
    }

    fn finish_later(&mut self, site: Site, result: &mut Option<Value>) {
        let Some(later) = self.values.heap.later.get(&site).cloned() else { return };
        if let Some(raised) = &later.raised {
            self.raise(raised);
        }
        self.add_result(result, &later.value);
    }
}
