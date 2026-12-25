use super::allocate::{capture, method_owner};
use super::context::ContextKey;
use super::heap::Heap;
use super::language::Language;
use super::table::{Fact, Values};
use crate::engine::{ContextId, Flow, Work};
use crate::graph::{Constant, FunctionId, LateForm, Site};
use crate::value::{Atom, Content, Source, Value};

#[derive(Clone, Debug, Default)]
pub(super) struct Inputs {
    pub(super) receiver: Option<Value>,
    pub(super) captures: Vec<Value>,
    pub(super) arguments: Vec<Value>,
}

pub(super) fn of_target<Late: LateForm>(flow: &Flow<Late>, target: &Atom, heap: &Heap, work: &mut Work<Fact>) -> Inputs {
    let mut load = |site: Site, key| {
        work.read(Fact::Object(site));

        heap.load(site, Some(&key), |_, wild| wild.clone(), &mut vec![])
    };
    match target {
        Atom::Closure(site, _) => {
            let captures = (0..flow.routine.captures.len()).map(|index| load(*site, capture(index))).collect();

            Inputs { captures, ..Inputs::default() }
        }
        Atom::Method(site, function) => Inputs { receiver: Some(load(*site, method_owner(*function))), ..Inputs::default() },
        Atom::Object(..) => Inputs { receiver: Some(Value::new(Content::atom(target.clone()))), ..Inputs::default() },
        _ => Inputs::default(),
    }
}

pub(super) fn unknown_inputs<Late: LateForm>(flow: &Flow<Late>, target: &Atom, heap: &Heap, work: &mut Work<Fact>) -> Inputs {
    let argument = |index| Value::unknown(Content::any(), Source::Argument(flow.function, index));

    Inputs { arguments: (0..).take(flow.routine.parameters.len()).map(argument).collect(), ..of_target(flow, target, heap, work) }
}

impl<L: Language> Values<'_, L> {
    pub(super) fn enter(&mut self, flow: &Flow<L::Late>, inputs: Inputs, apart: Option<FunctionId>, work: &mut Work<Fact>) -> Vec<ContextId> {
        let Inputs { receiver, captures, arguments } = inputs;
        let given = self.given(&captures, &arguments);
        let mut entered = vec![];
        for (class, receiver) in by_class(receiver) {
            let values: Vec<_> = receiver.into_iter().chain(captures.iter().cloned()).chain(arguments.iter().cloned()).collect();
            let key = ContextKey { function: flow.function, class, given: given.clone(), apart };
            let id = self.contexts.id(key, values.len());
            let cut: Vec<_> = (0..).zip(&values).map(|(index, value)| self.cut(value, Source::Input(id, index))).collect();
            let context = self.contexts.get_mut(id);
            let mut has_changed = !std::mem::replace(&mut context.is_started, true);
            for (own, value) in context.inputs.iter_mut().zip(&cut) {
                has_changed |= own.widen(value, self.limits.is_wide, &mut self.lost);
            }
            if has_changed {
                work.start(id);
            }
            entered.push(id);
        }

        entered
    }

    pub(super) fn apart(&self, function: FunctionId) -> Option<FunctionId> {
        if self.is_apart { Some(function) } else { self.contexts.key(self.current).apart }
    }

    fn given(&self, captures: &[Value], arguments: &[Value]) -> Vec<(usize, Vec<Atom>)> {
        let is_known = |atom: &Atom| atom.is_callable() || matches!(atom, Atom::Object(_, class) if self.language.is_stub(class));
        let is_given =
            |content: &Content| !content.is_open() && content.array().is_none() && !content.atoms().is_empty() && content.atoms().iter().all(is_known);
        let values = captures.iter().chain(arguments).enumerate();

        values.filter(|(_, value)| is_given(&value.content)).map(|(index, value)| (index, value.content.atoms().to_vec())).collect()
    }
}

fn by_class(receiver: Option<Value>) -> Vec<(Option<crate::graph::Name>, Option<Value>)> {
    let Some(receiver) = receiver else { return vec![(None, None)] };
    let content = &receiver.content;
    let mut classes: Vec<_> = content.classes().to_vec();
    classes.extend(content.atoms().iter().filter_map(|atom| match atom {
        Atom::Object(_, class) => Some(class.clone()),
        _ => None,
    }));
    classes.sort_unstable();
    classes.dedup();
    let mut parts = vec![];
    let mut rest = content.clone();
    for class in classes {
        let is_own = |atom: &Atom| matches!(atom, Atom::Object(_, own) if *own == class);
        let (mut own, others) = rest.split(is_own);
        if content.classes().contains(&class) {
            own.join(&Content::instance(class.clone()), &mut vec![]);
        }
        rest = others;
        parts.push((Some(class), Some(Value { content: own, ..receiver.clone() })));
    }
    let rest = Content::atoms_of(rest.atoms().iter().cloned()).without(&Constant::Absent);
    let open = Content::any_of(content.kinds());
    let mut others = rest;
    others.join(&open, &mut vec![]);
    if !others.is_nothing() {
        parts.push((None, Some(Value { content: others, ..receiver })));
    }

    parts
}
