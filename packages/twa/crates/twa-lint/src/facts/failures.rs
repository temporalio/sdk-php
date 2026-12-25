use super::zone::{Act, Zone, row};
use super::{Facts, Owner};
use std::collections::{BTreeMap, BTreeSet};
use twa_ir::engine::ContextId;
use twa_ir::graph::{BlockId, Constant, Creation, End, Instruction, Line, Name, Nothing, Operand, Register, Step};
use twa_ir::questions::{At, Walk, walk};
use twa_ir::value::Classes;
use twa_ir::values::{BoundRoutine, Language};
use twa_php::late::{ClassReference, Late};

const THROWABLE: &str = "throwable";
const CONDITION: &str = "a condition that is not known";

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Thrown {
    context: ContextId,
    line: Line,
    class: Option<Name>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Fact {
    Runs,
    Thrown(Thrown),
}

struct Search<'a> {
    facts: &'a Facts<'a>,
    starts: BTreeSet<ContextId>,
    found: BTreeMap<Thrown, bool>,
}

impl Facts<'_> {
    pub fn failures(&self, zone: &Zone) -> Vec<Act> {
        let starts = zone.starts().filter(|start| !self.bound.routine(*start).routine.is_coroutine).collect::<BTreeSet<_>>();
        let mut search = Search { facts: self, starts: starts.clone(), found: BTreeMap::new() };
        walk(&self.bound, &mut search, starts.into_iter().map(|start| (start, Fact::Runs)));
        let construct = |class: Option<Name>| class.map_or_else(|| "throw".into(), |class| format!("throw {class}"));
        let act = |(Thrown { context, line, class }, is_certain): (Thrown, bool)| Act {
            context,
            line,
            construct: construct(class),
            unknown: (!is_certain).then(|| CONDITION.into()),
        };

        search.found.into_iter().filter(|(thrown, _)| !matches!(self.owner(thrown.context), Owner::Sdk)).map(act).collect()
    }
}

impl Search<'_> {
    fn check_exit(&mut self, at: At<'_>, thrown: &Thrown) {
        if self.starts.contains(&at.context) && at.own.routine.blocks[at.place.block].handler.is_none() {
            *self.found.entry(thrown.clone()).or_default() |= !can_return(at.own);
        }
    }

    fn after_catch(&self, at: At<'_>, next: BlockId, thrown: &Thrown) -> Vec<Fact> {
        let Some((classes, body)) = self.catch(at) else { return vec![Fact::Thrown(thrown.clone())] };
        let is_caught = |own: &Name, class: &ClassReference| match class {
            ClassReference::Named(class) => Some(self.facts.bind.is_a(own, class)),
            ClassReference::Relative(_) | ClassReference::Value(_) => None,
        };
        let caught: Vec<_> = classes.iter().map(|class| thrown.class.as_ref().and_then(|own| is_caught(own, class))).collect();
        if next == body {
            caught.iter().any(|caught| *caught != Some(false)).then_some(Fact::Runs).into_iter().collect()
        } else {
            caught.iter().all(|caught| *caught != Some(true)).then(|| Fact::Thrown(thrown.clone())).into_iter().collect()
        }
    }

    fn catch(&self, at: At<'_>) -> Option<(Vec<ClassReference>, BlockId)> {
        let routine = self.facts.bind.routine(at.own.key.function);
        let block = &routine.blocks[at.place.block];
        let End::Branch { condition: Operand::Register(condition), then, .. } = &block.end else { return None };
        let test = block.steps.iter().find(|step| step.into == Some(*condition))?;
        match &test.instruction {
            Instruction::Late(Late::InstanceOf(Operand::Register(error), classes)) if is_error(at.own, *error) => Some((classes.clone(), *then)),
            _ => None,
        }
    }
}

impl Walk for Search<'_> {
    type Fact = Fact;

    fn step(&mut self, _: At<'_>, _: &Step<Nothing>, fact: &Fact) -> Vec<Fact> {
        vec![fact.clone()]
    }

    fn enter(&mut self, _: At<'_>, _: &Step<Nothing>, _: ContextId, fact: &Fact) -> Vec<Fact> {
        (*fact == Fact::Runs).then_some(Fact::Runs).into_iter().collect()
    }

    fn leave(&mut self, at: At<'_>, _: &Step<Nothing>, _: ContextId, fact: &Fact) -> Vec<Fact> {
        if let Fact::Thrown(thrown) = fact {
            self.check_exit(at, thrown);
        }

        vec![fact.clone()]
    }

    fn end(&mut self, at: At<'_>, end: &End, next: Option<BlockId>, fact: &Fact) -> Vec<Fact> {
        let is_again = matches!(end, End::Throw(Operand::Register(error)) if is_error(at.own, *error));
        match (fact, end) {
            (Fact::Runs, End::Throw(_)) if is_again => vec![],
            (Fact::Runs, End::Throw(value)) => {
                let thrown = Thrown { context: at.context, line: at.line(), class: class(at.own, value) };
                self.check_exit(at, &thrown);

                vec![Fact::Thrown(thrown)]
            }
            (Fact::Runs, _) => vec![Fact::Runs],
            (Fact::Thrown(thrown), End::Throw(_)) if is_again => {
                self.check_exit(at, thrown);

                vec![fact.clone()]
            }
            (Fact::Thrown(thrown), End::Branch { .. } | End::Jump(_)) => next.map(|next| self.after_catch(at, next, thrown)).unwrap_or_default(),
            (Fact::Thrown(_), End::Throw(_) | End::Return(_) | End::Suspend { .. } | End::Exit(_)) => vec![],
        }
    }
}

fn can_return(own: &BoundRoutine) -> bool {
    own.routine.blocks.iter().zip(&own.reached).any(|(block, is_reached)| *is_reached && matches!(block.end, End::Return(_)))
}

fn is_error(own: &BoundRoutine, register: Register) -> bool {
    own.routine.blocks.iter().any(|block| block.error == Some(register))
}

fn class(own: &BoundRoutine, value: &Operand) -> Option<Name> {
    let Operand::Register(register) = value else { return None };
    let step = own.routine.blocks.iter().flat_map(|block| &block.steps).find(|step| step.into == Some(*register))?;
    match &step.instruction {
        Instruction::New(Creation::Object { class, .. }) => Some(class.clone()),
        Instruction::Compute(_, operands) if row(step) == Some(THROWABLE) => match operands.first() {
            Some(Operand::Constant(Constant::Text(class))) => Some(String::from_utf8_lossy(class).into()),
            _ => None,
        },
        _ => None,
    }
}
