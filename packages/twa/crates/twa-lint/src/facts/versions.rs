use super::Facts;
use std::collections::BTreeSet;
use twa_ir::engine::ContextId;
use twa_ir::graph::{Constant, End, Instruction, Line, Nothing, Operand, Row, Site, Step};
use twa_ir::value::{Atom, Content, Shape};
use twa_ir::values::{Observer, Spot, View};
use twa_php::language::Operator;
use twa_temporal::sdk;

const GET_VERSION: &str = "Temporal\\Workflow::getVersion";

#[derive(Default)]
pub(super) struct Versions {
    promises: BTreeSet<Site>,
    uses: Vec<Use>,
}

struct Use {
    spot: Spot,
    promises: BTreeSet<Site>,
    is_certain: bool,
}

pub struct VersionUse {
    pub context: ContextId,
    pub line: Line,
    pub is_certain: bool,
}

impl Facts<'_> {
    pub fn uses_of_a_version_promise(&self) -> Vec<VersionUse> {
        let versions = &self.answers.versions;
        let uses = versions.uses.iter().filter(|own| !own.promises.is_disjoint(&versions.promises));

        uses.map(|own| VersionUse { context: own.spot.context, line: own.spot.line, is_certain: own.is_certain }).collect()
    }
}

impl Versions {
    fn add(&mut self, spot: Spot, content: &Content) {
        let promises = promises(content);
        if !promises.is_empty() {
            self.uses.push(Use { spot, promises, is_certain: content.single().is_some() || content.array().is_some() });
        }
    }

    fn test(&mut self, spot: Spot, content: &Content) {
        if content.single().is_some() {
            self.add(spot, content);
        }
    }
}

impl Observer for Versions {
    fn step(&mut self, spot: Spot, step: &Step<Nothing>, view: &dyn View) {
        let Instruction::Compute(row, operands) = &step.instruction else { return };
        if &*row.name == GET_VERSION {
            self.promises.insert(spot.site);
        }
        let contents: Vec<_> = operands.iter().map(|operand| view.value(operand).content).collect();
        match Operator::of(row) {
            Some(Operator::ToBool | Operator::Not) => contents.iter().for_each(|content| self.test(spot, content)),
            Some(operator) if is_calculation(operator) && !contents.iter().any(is_null) => contents.iter().for_each(|content| self.add(spot, content)),
            None if is_sent(row, view, operands) => contents.iter().for_each(|content| self.add(spot, content)),
            _ => {}
        }
    }

    fn end(&mut self, spot: Spot, end: &End, view: &dyn View) {
        if let End::Branch { condition, .. } = end {
            self.test(spot, &view.value(condition).content);
        }
    }
}

fn is_calculation(operator: Operator) -> bool {
    matches!(
        operator,
        Operator::Add
            | Operator::Subtract
            | Operator::Multiply
            | Operator::Divide
            | Operator::Modulo
            | Operator::Power
            | Operator::Concat
            | Operator::Equal
            | Operator::NotEqual
            | Operator::Identical
            | Operator::NotIdentical
            | Operator::Less
            | Operator::LessOrEqual
            | Operator::Compare
            | Operator::ToInt
            | Operator::ToFloat
            | Operator::ToText
    )
}

fn is_sent(row: &Row, view: &dyn View, operands: &[Operand]) -> bool {
    sdk::method(&row.name).is_some_and(|method| !method.awaits) && view.effect(row, operands).sends.is_some()
}

fn is_null(content: &Content) -> bool {
    matches!(content.single(), Some(Atom::Constant(Constant::Null)))
}

fn promises(content: &Content) -> BTreeSet<Site> {
    let own = content.atoms().iter().filter_map(|atom| if let Atom::Object(site, _) = atom { Some(*site) } else { None });
    let below = content.array().into_iter().flat_map(Shape::values).flat_map(|value| promises(&value.content));

    own.chain(below).collect()
}
