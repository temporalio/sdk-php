use super::frame::Frame;
use super::names::Variable;
use super::own::{self, GUESS};
use super::tree::{Ending, Tree};
use twa_ir::graph::{BlockId, End, Nothing, Operand, Step};

impl Frame<'_> {
    pub fn outcome(mut self, block: BlockId, last: Option<&Step<Nothing>>) -> Tree {
        let end = &self.body.routine.blocks[block].end;
        if let (None, End::Return(value)) = (last, end) {
            let value = if *value == Operand::ABSENT { "Null".into() } else { self.operand(value) };

            return self.record(format!("[asks |-> 0, value |-> {value}]"));
        }
        let index = self.body.guesses().iter().position(|guess| guess.0 == block).map_or(0, |position| position + 1);
        let guess =
            last.filter(|step| own::is(step, GUESS)).and_then(|step| Some((step.instruction.operands().first().map(|value| self.operand(value))?, step.into?)));
        let (value, answer, then) = match (guess, end) {
            (Some((value, into)), End::Jump(next)) => {
                let answer = self.name(into);
                self.set(Variable::Register(into), answer.clone());
                let names = std::mem::take(&mut self.names);

                (value, answer, (names, self.go(*next)))
            }
            _ => ("Opaque".into(), "answer".into(), (vec![], self.record("[asks |-> 0, value |-> answer]".into()))),
        };
        let (names, then) = then;

        Tree { names, ending: Ending::Guess { value, index, answer, then: then.into() } }
    }

    pub fn passed(&self, next: BlockId) -> String {
        let changes: Vec<_> = self.changes(&self.body.live(next)).into_iter().map(|(name, value)| format!("!.{name} = {value}")).collect();
        let variables = if changes.is_empty() { "v".into() } else { format!("[v EXCEPT {}]", changes.join(", ")) };

        format!("{}({}, {variables}, given)", self.body.block_name(next), self.state)
    }
}
