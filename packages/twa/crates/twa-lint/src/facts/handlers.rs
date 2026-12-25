use super::Facts;
use std::collections::BTreeMap;
use twa_ir::engine::ContextId;
use twa_ir::graph::{FunctionId, Instruction, Line, Name, Nothing, Step};
use twa_ir::questions::Caller;
use twa_ir::value::Atom;
use twa_ir::values::{Bound, BoundRoutine, CallSite, Observer, Spot, View};
use twa_php::bind::Made;
use twa_temporal::sdk::{self, MessageKind};

const INVOKE: &str = "__invoke";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Role {
    Handler(MessageKind),
    Validator,
}

struct Handler {
    spot: Spot,
    role: Role,
    is_named: bool,
    target: Target,
}

enum Target {
    Function(FunctionId),
    Object(Name),
}

#[derive(Default)]
pub(super) struct Registered(Vec<Handler>);

pub(super) fn is_query(own: &BoundRoutine, call: CallSite) -> bool {
    match &own.routine.blocks[call.block].steps[call.step].instruction {
        Instruction::Compute(row, _) => sdk::method(&row.name).and_then(|method| method.handler).is_some_and(|handler| handler.kind == MessageKind::Query),
        _ => false,
    }
}

impl Registered {
    pub fn starts(&self, bound: &Bound, role: Role) -> BTreeMap<ContextId, Option<Caller>> {
        let mut starts = BTreeMap::new();
        for Handler { spot, target, .. } in self.0.iter().filter(|handler| handler.role == role) {
            let own = bound.routine(spot.context);
            let is_here = |place: &CallSite| own.sites[place.block][place.step] == spot.site;
            let called = own.calls.iter().filter(|(place, _)| is_here(place)).flat_map(|(_, contexts)| contexts);
            let is_target = |context: &&ContextId| matches!(target, Target::Function(function) if *function == bound.routine(**context).key.function);
            let caller = Caller { context: spot.context, line: spot.line, unknown: None };
            starts.extend(called.filter(is_target).map(|context| (*context, Some(caller.clone()))));
        }

        starts
    }
}

impl Facts<'_> {
    pub fn foreign_handlers(&self) -> Vec<(ContextId, Line, String)> {
        let registered = self.answers.registered.0.iter().filter(|handler| handler.is_named);

        registered.filter_map(|own| Some((own.spot.context, own.spot.line, self.foreign(&own.target)?))).collect()
    }

    fn foreign(&self, target: &Target) -> Option<String> {
        let (owner, method) = match target {
            Target::Object(owner) => (owner.clone(), INVOKE.into()),
            Target::Function(function) => match self.bind.made(*function)? {
                Made::Scoped { scope, .. } => {
                    let method = self.bind.index.routine(self.bind.source(*function)).routine.name.clone();
                    self.bind.index.class(&scope.class).ok()?.method(&method).ok()??;

                    (scope.class.clone(), method)
                }
                _ => return None,
            },
        };

        (!owner.eq_ignore_ascii_case(self.workflow.class.name()) && !owner.is_empty()).then(|| format!("{owner}::{method}()"))
    }
}

impl Observer for Registered {
    fn step(&mut self, spot: Spot, step: &Step<Nothing>, view: &dyn View) {
        let Instruction::Compute(row, operands) = &step.instruction else { return };
        let Some(handler) = sdk::method(&row.name).and_then(|method| method.handler) else { return };
        let target = |atom: &Atom| match atom {
            Atom::Function(function) | Atom::Closure(_, function) | Atom::Method(_, function) => Some(Target::Function(*function)),
            Atom::Object(_, class) => Some(Target::Object(class.clone())),
            _ => None,
        };
        let closures = [(Some(handler.closure), Role::Handler(handler.kind)), (handler.validator, Role::Validator)];
        for (operand, role) in closures.into_iter().filter_map(|(position, role)| Some((operands.get(position?)?, role))) {
            let targets = view.value(operand).content.atoms().iter().filter_map(target).collect::<Vec<_>>();
            self.0.extend(targets.into_iter().map(|target| Handler { spot, role, is_named: handler.name.is_some(), target }));
        }
    }
}
