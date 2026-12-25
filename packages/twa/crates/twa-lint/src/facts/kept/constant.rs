use twa_ir::context::ContextId;
use twa_ir::effect::Outcome;
use twa_ir::graph::{BlockId, Constant, Instruction, Meaning, Name, Nothing, Operand, Register, Step};
use twa_ir::questions::Touches;
use twa_ir::values::BoundRoutine;

#[derive(Clone, Debug, PartialEq)]
pub enum Tree {
    Constant(Constant),
    Made(Name, Vec<Tree>),
}

pub struct Routine<'a> {
    pub context: ContextId,
    pub own: &'a BoundRoutine,
    pub touches: &'a Touches,
}

impl Routine<'_> {
    pub fn steps(&self) -> impl Iterator<Item = ((BlockId, usize), &Step<Nothing>)> {
        let blocks = self.own.routine.blocks.iter().enumerate();

        blocks.flat_map(|(block, own)| own.steps.iter().enumerate().map(move |(position, step)| ((block, position), step)))
    }

    pub fn definition(&self, register: Register) -> Option<((BlockId, usize), &Step<Nothing>)> {
        let mut definitions = self.steps().filter(|(_, step)| step.into == Some(register));
        let first = definitions.next()?;

        definitions.next().is_none().then_some(first)
    }

    pub fn tree(&self, operand: &Operand) -> Option<Tree> {
        let register = match operand {
            Operand::Constant(constant) => return Some(Tree::Constant(constant.clone())),
            Operand::Register(register) => *register,
            Operand::Slot(_) | Operand::Function(_) => return None,
        };
        let (place, step) = self.definition(register)?;
        match &step.instruction {
            Instruction::Store(_, value) => self.tree(value),
            Instruction::Compute(row, operands) => {
                let operands = operands.iter().map(|operand| self.tree(operand)).collect::<Option<_>>()?;

                self.gives_equal_values(place, row.meaning).then(|| Tree::Made(row.name.clone(), operands))
            }
            _ => None,
        }
    }

    fn gives_equal_values(&self, (block, position): (BlockId, usize), meaning: Meaning) -> bool {
        if meaning != Meaning::Other {
            return meaning != Meaning::Claim;
        }
        let site = self.own.sites[block].get(position);
        let effect = site.and_then(|site| self.touches.at(self.context, *site)).and_then(|touch| touch.effect.as_ref());

        effect.is_some_and(|effect| effect.is_pure() && matches!(&effect.result, Outcome::Value(content) if !content.has_objects()))
    }
}
