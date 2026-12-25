use super::evaluate::{Verdict, changed, copied, evaluate, has_floats};
use super::hidden::After;
use super::language::Language;
use super::machine::Machine;
use super::table::Fact;
use crate::graph::{Constant, Key, Meaning, Row};
use crate::value::{Atom, Content, Kinds, Origins, Shape, Source, Value};
use std::rc::Rc;

impl<L: Language> Machine<'_, '_, L> {
    pub(super) fn compute(&mut self, row: &Rc<Row>, operands: Vec<Value>) -> Option<Value> {
        match (row.meaning, operands.as_slice()) {
            (Meaning::Copy | Meaning::Change, [value]) => Some(self.copy(row, value)),
            (Meaning::List, values) => {
                let mut shape = Shape::default();
                values.iter().for_each(|value| shape.push(value.clone(), &mut self.values.lost));

                Some(self.settle(Value::new(Content::shape(shape))))
            }
            (Meaning::Map, values) => Some(self.map(values)),
            (Meaning::Item, [container, key]) => {
                self.check_key(&container.content, &key.content);
                let key = self.constant_key(key);
                let raw = self.raw_index(container, key.as_ref());

                Some(self.dereference(raw))
            }
            _ => self.operate(row, operands),
        }
    }

    fn constant_key(&self, value: &Value) -> Option<Key> {
        match value.content.single() {
            Some(Atom::Constant(constant)) => self.values.language.key(constant),
            _ => None,
        }
    }

    fn map(&mut self, values: &[Value]) -> Value {
        let mut shape = Shape::default();
        for pair in values.as_chunks::<2>().0 {
            self.check_key(&Content::any_of(Kinds::ARRAY), &pair[0].content);
            let key = self.constant_key(&pair[0]);
            shape.set(key.as_ref(), pair[1].clone(), &mut self.values.lost);
        }

        self.settle(Value::new(Content::shape(shape)))
    }

    fn copy(&mut self, row: &Rc<Row>, value: &Value) -> Value {
        let can_fail = |constant: &Constant| changed(row, constant).is_none_or(|new| row.meaning == Meaning::Copy && row.can_throw && new != *constant);
        if value.content.constants().any(can_fail) {
            self.raise_unknown(Content::any_of(Kinds::OBJECT));
        }
        let content = copied(row, &value.content);
        if !value.content.constants().any(can_fail) {
            self.decide(&content);
        }
        if content == value.content {
            return value.clone();
        }
        let name = value.name.map(|name| self.values.names.row(row, &[name]));
        let value = self.settle(Value { content, name, origins: value.origins.clone() });

        self.refined(&value)
    }

    fn record_suspended(&mut self, contents: &[Content]) {
        for atom in contents.iter().flat_map(Content::atoms) {
            let Atom::Coroutine(site) = atom else { continue };
            self.work.read(Fact::Coroutine(*site));
            let contexts = self.values.heap.coroutines.get(site).cloned().unwrap_or_default();
            for record in [&mut self.values.record.calls, &mut self.values.record.suspended] {
                record.entry((self.context, self.site)).or_default().extend(&contexts);
            }
        }
    }

    fn decide(&mut self, content: &Content) {
        let constant = match content.single() {
            Some(Atom::Constant(constant)) => Some(constant),
            _ => None,
        };
        self.values.record.add_result(self.context, self.site, constant);
    }

    fn operate(&mut self, row: &Rc<Row>, operands: Vec<Value>) -> Option<Value> {
        let operands = match self.run_hidden(row, operands) {
            After::Operands(operands) => operands,
            After::Result(result) => return Some(result),
            After::Stop => return None,
        };
        let contents: Vec<_> = operands.iter().map(|value| value.content.clone()).collect();
        let verdict = evaluate(self.values.language, row, &contents);
        if matches!(verdict, Verdict::Effect(_)) {
            for position in self.values.language.called(row, &contents) {
                self.start_called(&operands[position]);
            }
            if self.values.language.gives_suspended(row) {
                self.record_suspended(&contents);
            }
        }
        let content = match verdict {
            Verdict::Known(content) => {
                self.decide(&content);

                content
            }
            Verdict::Effect(effect) if effect.is_pure() => {
                if let Some(raised) = effect.throws.content() {
                    self.raise_unknown(raised);
                }
                match effect.result {
                    crate::effect::Outcome::Value(content) | crate::effect::Outcome::Later { value: content, .. } => content,
                }
            }
            Verdict::Effect(effect) => return self.apply(&effect, operands),
        };
        let names: Option<Vec<_>> = operands.iter().map(|value| value.name).collect();
        let is_same = matches!(row.meaning, Meaning::Same | Meaning::NotSame) && names.as_ref().is_some_and(|names| names.first() == names.last());
        if is_same && !has_floats(&contents[0]) && !contents[0].kinds().has(Kinds::ARRAY) && contents[0].array().is_none() {
            let content = Content::constant(Constant::Bool(row.meaning == Meaning::Same));
            self.decide(&content);

            return Some(self.settle(Value::new(content)));
        }
        let is_simple = |content: &Content| !content.has_objects() && content.array().is_none() && !content.kinds().has(Kinds::ARRAY);
        let is_stable = contents.iter().all(is_simple) || !row.can_throw && is_simple(&content) && !contents.iter().any(Content::has_cells);
        let name = names.filter(|_| is_stable).map(|names| self.values.names.row(row, &names));
        let origins = match row.meaning {
            Meaning::ItemAt => operands[0].origins.below(),
            _ if !content.has_objects() => Origins::default(),
            _ => Source::Step(self.site).into(),
        };
        let value = self.settle(Value { name, origins, content });

        Some(self.refined(&value))
    }
}
