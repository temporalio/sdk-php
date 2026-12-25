use super::{Facts, construct, side_effect};
use twa_ir::engine::ContextId;
use twa_ir::graph::{Creation, FunctionId, Instruction, Line, Name, Nothing, Operand, Step};
use twa_ir::questions::Ways;
use twa_php::language::Operator;
use twa_temporal::sdk;

pub struct LateCommand {
    pub context: ContextId,
    pub line: Line,
    pub way: Vec<ContextId>,
    pub construct: String,
    pub unknown: Option<Name>,
}

impl Facts<'_> {
    pub fn commands_of_destructors(&self) -> Vec<LateCommand> {
        let mut found = vec![];
        for context in self.ways.contexts() {
            let own = self.bound.routine(context);
            for (place, started) in &own.calls {
                let steps = &own.routine.blocks[place.block].steps;
                let Some(destructor) = destructor_of(&steps[place.step], steps) else { continue };
                let runs = started.iter().filter(|started| {
                    let own = self.bound.routine(**started);

                    own.key.function == destructor && !own.routine.is_coroutine
                });
                let commands = runs.flat_map(|_| self.commands_after(destructor));
                let nearest = commands.min_by_key(|command| (command.unknown.is_some(), command.way.len()));
                found.extend(nearest.map(|command| LateCommand { context, line: steps[place.step].line, ..command }));
            }
        }

        found
    }

    fn commands_after(&self, function: FunctionId) -> Vec<LateCommand> {
        let ways = Ways::new(&self.bound, &[function], side_effect::is_closure);
        let commands = ways.contexts().filter_map(|context| {
            let (line, construct) = self.command_in(context)?;
            let way = ways.to(context)?;
            let unknown = way.iter().find_map(|caller| caller.unknown.clone());

            Some(LateCommand { context, line, way: way.into_iter().map(|caller| caller.context).chain([context]).collect(), construct, unknown })
        });

        commands.collect()
    }

    fn command_in(&self, context: ContextId) -> Option<(Line, String)> {
        let own = self.bound.routine(context);
        let steps = own.routine.blocks.iter().zip(&own.sites).flat_map(|(block, sites)| block.steps.iter().zip(sites));

        steps.into_iter().find_map(|(step, site)| {
            let Instruction::Compute(row, _) = &step.instruction else { return None };
            let sends = self.touches.at(context, *site).and_then(|touch| touch.effect.as_ref()).is_some_and(|effect| effect.sends.is_some());
            let waits = || sdk::method(&row.name).is_some_and(|method| method.awaits);

            (sends || waits()).then(|| (step.line, construct(&row.name)))
        })
    }
}

fn destructor_of(step: &Step<Nothing>, steps: &[Step<Nothing>]) -> Option<FunctionId> {
    let Instruction::Compute(row, operands) = &step.instruction else { return None };
    let destructor = operands.first().filter(|_| Operator::of(row) == Some(Operator::Destroy))?;

    steps.iter().find_map(|step| match &step.instruction {
        Instruction::New(Creation::Method { targets, .. }) if step.into.map(Operand::Register).as_ref() == Some(destructor) => {
            targets.first().map(|(_, function)| *function)
        }
        _ => None,
    })
}
