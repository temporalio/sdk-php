use super::{CallId, Condition, FunctionId, Graph, Mark, ParameterId, Target};
use std::collections::{BTreeSet, VecDeque};

pub struct Proof<'g> {
    graph: &'g Graph,
    trusted: BTreeSet<CallId>,
    marks: Vec<Vec<Mark>>,
    queue: VecDeque<FunctionId>,
}

impl<'g> Proof<'g> {
    pub fn new(graph: &'g Graph, infected: &[FunctionId], trusted: BTreeSet<CallId>) -> Self {
        let mut proof = Self {
            graph,
            trusted,
            marks: vec![vec![]; graph.functions().len()],
            queue: VecDeque::new(),
        };
        for function in infected {
            proof.add(*function, Mark::Red);
        }
        for (row, call) in graph.calls().iter().enumerate() {
            if !call.target.parameters.is_empty() {
                proof.examine(CallId::new(row));
            }
        }
        while let Some(function) = proof.queue.pop_front() {
            for call in graph.callers_of(function) {
                proof.examine(*call);
            }
        }
        proof
    }

    pub fn has(&self, call: CallId, mark: Mark) -> bool {
        match (self.condition(call), mark) {
            (Condition::Always, Mark::Red) => true,
            (Condition::WhenRed(parameters), Mark::Calls(parameter)) => {
                parameters.contains(&parameter)
            }
            _ => false,
        }
    }

    pub fn trusts(&self, call: CallId) -> bool {
        self.trusted.contains(&call)
    }

    fn examine(&mut self, call: CallId) {
        let caller = self.graph.call(call).caller;
        if self.marks[caller.row()].contains(&Mark::Red) {
            return;
        }
        match self.condition(call) {
            Condition::Always => self.add(caller, Mark::Red),
            Condition::WhenRed(parameters) => {
                for parameter in parameters {
                    if self.graph.is_inside(caller, parameter.function) {
                        self.add(caller, Mark::Calls(parameter));
                    }
                }
            }
        }
    }

    fn add(&mut self, function: FunctionId, mark: Mark) {
        let marks = &mut self.marks[function.row()];
        if !marks.contains(&mark) {
            marks.push(mark);
            self.queue.push_back(function);
        }
    }

    fn condition(&self, id: CallId) -> Condition {
        let call = self.graph.call(id);
        let condition = each(&call.target, |called| {
            self.condition_of(called, |parameter| {
                let value = call.argument(parameter.position);
                value.map_or(Condition::NEVER, |value| {
                    each(value, |given| {
                        self.condition_of(given, |_| Condition::NEVER)
                    })
                })
            })
        });
        match condition {
            Condition::Always if self.trusts(id) => Condition::NEVER,
            condition => condition,
        }
    }

    fn condition_of(
        &self,
        function: FunctionId,
        argument: impl Fn(ParameterId) -> Condition,
    ) -> Condition {
        let conditions = self.marks[function.row()].iter().map(|mark| match mark {
            Mark::Red => Condition::Always,
            Mark::Calls(parameter) if parameter.function == function => argument(*parameter),
            Mark::Calls(parameter) => Condition::WhenRed(vec![*parameter]),
            Mark::NotKnown => Condition::NEVER,
        });
        conditions.fold(Condition::NEVER, Condition::or)
    }
}

fn each(target: &Target, condition_of: impl Fn(FunctionId) -> Condition) -> Condition {
    if target.is_empty() || target.nothing || target.unknown.is_some() {
        return Condition::NEVER;
    }
    let mut all = Condition::Always;
    for parameter in &target.parameters {
        all = all.and(Condition::WhenRed(vec![*parameter]));
    }
    for function in &target.functions {
        if all == Condition::NEVER {
            break;
        }
        all = all.and(condition_of(*function));
    }
    all
}
