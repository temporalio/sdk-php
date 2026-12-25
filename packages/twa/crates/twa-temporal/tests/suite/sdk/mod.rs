mod activity;
mod answers;
mod child;
mod external;
mod failure;
mod handler;
mod nexus;
mod operation;
mod promise;
mod shown;
mod timer;
mod waited;
mod workflow;

use crate::kit::with_body;
use shown::shown;
use twa_ir::graph::{End, FunctionId, Instruction, Nothing, Row, Step};
use twa_ir::value::Content;
use twa_ir::values::{Engine, Entry, Observer, Spot, View};
use twa_php::bind::{Bind, Made};
use twa_temporal::library::Library;
use twa_temporal::sdk::{self, Operation};
use twa_temporal::workflow::Workflow;

const WRONG_USE: &str = "wrong use of the SDK";

struct Run {
    start: FunctionId,
    sent: Vec<String>,
    operations: Vec<Operation>,
    result: Content,
}

impl Observer for Run {
    fn step(&mut self, _: Spot, step: &Step<Nothing>, view: &dyn View) {
        let Instruction::Compute(row, operands) = &step.instruction else { return };
        let Some(method) = sdk::method(&row.name) else { return };
        let operands: Vec<_> = operands.iter().map(|operand| view.value(operand).content).collect();
        self.sent.extend(command(row, &(method.effect)(&operands).sends).map(|command| call(&command, &operands)));
        self.operations.extend(method.operation.map(|operation| operation(&operands)));
    }

    fn end(&mut self, _: Spot, end: &End, view: &dyn View) {
        if let End::Return(value) = end
            && view.context().function == self.start
        {
            self.result.join(&view.value(value).content, &mut vec![]);
        }
    }
}

fn command(row: &Row, sends: &Option<twa_ir::graph::Name>) -> Option<String> {
    let is_wrong_use = *row.name == *WRONG_USE;

    sends.as_ref().or(is_wrong_use.then_some(&row.name)).map(ToString::to_string)
}

fn call(command: &str, operands: &[Content]) -> String {
    let mut operands: Vec<_> = operands.iter().map(shown).collect();
    let last = operands.iter().rposition(|operand| operand != "null").map_or(0, |last| last + 1);
    operands.truncate(last);

    format!("{command}({})", operands.join(", "))
}

fn run(name: &str, body: &str) -> Run {
    let index = with_body(name, body);
    let bind = Bind::new(&index, &Library::AnyRun);
    let workflow = Workflow::of(&index, "Greetings\\Flow\\Flow").unwrap_or_else(|missing| panic!("{missing}")).expect("a workflow");
    let method = workflow.start;
    let start = bind.add(Made::Scoped { function: method.function, scope: method.scope.clone(), called: method.declared_in.clone(), given: None });
    let entry = Entry { function: start, receiver: None, arguments: vec![], is_apart: false };

    Engine::new(&bind, &[entry]).ask(Run { start, sent: vec![], operations: vec![], result: Content::default() })
}

fn sent(name: &str, body: &str) -> Vec<String> {
    run(name, body).sent
}

fn result(name: &str, body: &str) -> String {
    shown(&run(name, body).result)
}

fn operation(name: &str, body: &str) -> Operation {
    run(name, body).operations.remove(0)
}
