use super::{Facts, construct};
use std::collections::BTreeSet;
use twa_ir::engine::ContextId;
use twa_ir::graph::{Constant, Instruction, Line, Name, Nothing, Operand, Step};
use twa_ir::values::{BoundRoutine, Language};
use twa_php::late::{Callee, ClassReference, Late, Step as LateStep};

const CONSTRUCTOR: &str = "__construct";

impl Facts<'_> {
    pub fn outer_calls(&self, is_wanted: impl Fn(&str) -> bool) -> Vec<(ContextId, Line, String)> {
        let of = |context| self.names_called_in(context).into_iter().filter(|(_, name)| is_wanted(name)).map(move |(line, name)| (context, line, name));
        let wanted: Vec<_> = self.ways.contexts().flat_map(of).collect();
        let places: BTreeSet<_> = wanted.iter().map(|(context, line, _)| (*context, *line)).collect();
        let is_inner = |context: ContextId| self.ways.to(context).is_some_and(|way| way.iter().any(|caller| places.contains(&(caller.context, caller.line))));

        wanted.into_iter().filter(|(context, ..)| !is_inner(*context)).map(|(context, line, name)| (context, line, construct(&name))).collect()
    }

    fn names_called_in(&self, context: ContextId) -> BTreeSet<(Line, Name)> {
        let own = self.bound.routine(context);
        let source = self.bind.routine(own.key.function);
        let read = own.origins.iter().zip(&source.blocks).flat_map(|(read, block)| read.iter().filter_map(|step| block.steps.get(*step)));
        let written = read.filter_map(|step| Some((step.line, self.name_of(callee(step)?)?)));

        written.chain(rows(own)).collect()
    }

    fn name_of(&self, callee: &Callee) -> Option<Name> {
        match callee {
            Callee::Function(names) => names.iter().find(|name| self.bind.index.function(name).is_ok()).or(names.last()).cloned(),
            Callee::ClassMethod { class: ClassReference::Named(class), name: Operand::Constant(Constant::Text(name)) }
            | Callee::Above { class, name: Operand::Constant(Constant::Text(name)), .. } => Some(format!("{class}::{}", String::from_utf8_lossy(name)).into()),
            Callee::New(ClassReference::Named(class)) => Some(format!("{class}::{CONSTRUCTOR}").into()),
            _ => None,
        }
    }
}

fn callee(step: &LateStep) -> Option<&Callee> {
    match &step.instruction {
        Instruction::Late(Late::Call(called)) => Some(&called.callee),
        Instruction::Late(Late::Prepare(callee)) => Some(callee),
        _ => None,
    }
}

fn rows(own: &BoundRoutine) -> impl Iterator<Item = (Line, Name)> {
    let row = |step: &Step<Nothing>| if let Instruction::Compute(row, _) = &step.instruction { Some((step.line, row.name.clone())) } else { None };

    own.routine.blocks.iter().flat_map(|block| &block.steps).filter_map(row)
}
