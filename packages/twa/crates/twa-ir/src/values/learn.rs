use super::evaluate::{Verdict, copied, evaluate};
use super::language::Language;
use super::machine::Machine;
use crate::effect::Outcome;
use crate::graph::{Constant, Meaning, Row};
use crate::value::{Atom, Content, NameId, NameKey};

impl<L: Language> Machine<'_, '_, L> {
    pub(super) fn learn(&mut self, name: NameId, truth: bool) -> bool {
        self.narrow(name, Content::constant(Constant::Bool(truth)))
    }

    fn fact(&self, name: NameId) -> Content {
        match &**self.values.names.key(name) {
            NameKey::Constant(constant) => Content::constant(constant.clone()),
            NameKey::Function(function) => Content::function(*function),
            NameKey::Visit(..) | NameKey::Part(..) | NameKey::Row(..) => self.state.facts.get(&name).cloned().unwrap_or_else(Content::any),
        }
    }

    fn narrow(&mut self, name: NameId, content: Content) -> bool {
        let old = self.fact(name);
        let new = old.meet(&content, self.values.language);
        if new.is_nothing() {
            return false;
        }
        if new == old {
            return true;
        }
        let truth = match new.single() {
            Some(Atom::Constant(Constant::Bool(truth))) => Some(*truth),
            _ => None,
        };
        self.state.facts.insert(name, new.clone());
        let key = self.values.names.key(name).clone();
        if let NameKey::Row(number, operands) = &*key
            && let row = self.values.names.known_row(*number).clone()
            && row.meaning.is_copy()
        {
            let language = self.values.language;
            let source = self.fact(operands[0]).keep(|part| !copied(&row, part).meet(&new, language).is_nothing());

            return self.narrow(operands[0], source);
        }
        match (&*key, truth) {
            (NameKey::Row(number, operands), Some(truth)) => {
                let row = self.values.names.known_row(*number).clone();

                self.learn_operands(&row, operands, truth)
            }
            _ => true,
        }
    }

    fn learn_operands(&mut self, row: &Row, operands: &[NameId], truth: bool) -> bool {
        let mut contents: Vec<_> = operands.iter().map(|name| self.fact(*name)).collect();
        let wanted = Constant::Bool(truth);
        for index in 0..operands.len() {
            let old = contents[index].clone();
            let mut new = old.keep(|part| {
                contents[index] = part.clone();

                match evaluate(self.values.language, row, &contents) {
                    Verdict::Known(content) => content.has(&wanted),
                    Verdict::Effect(effect) => matches!(&effect.result, Outcome::Value(content) if content.has(&wanted)),
                }
            });
            if truth && index == 0 {
                new = new.with_classes(&self.values.language.instances(row, &contents), self.values.language);
            }
            if (row.meaning == Meaning::Same && truth) || (row.meaning == Meaning::NotSame && !truth) {
                let other = &contents[1 - index];
                if !super::evaluate::has_floats(other) {
                    new = new.meet(other, self.values.language);
                }
            }
            if !self.narrow(operands[index], new.clone()) {
                return false;
            }
            contents[index] = new;
        }

        true
    }
}
