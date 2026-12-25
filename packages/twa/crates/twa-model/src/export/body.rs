use super::answers::keep;
use super::cut::cut;
use super::guess::guess;
use super::inline::is_changed;
use super::last::ends_a_block;
use super::layout::Layout;
use super::names::{self, Variable};
use super::raise::raise;
use super::risk::risk;
use super::skip::skip;
use super::sources::Sources;
use super::thread::thread;
use super::watch::watch;
use super::writes::Others;
use crate::table::Table;
use std::collections::{BTreeMap, BTreeSet};
use twa_ir::engine::{ContextId, Live};
use twa_ir::graph::{BlockId, Creation, End, FunctionId, Instruction, Line, Nothing, Operand, Parameter, Passing, Register, Routine, Slot};

pub(super) struct Body {
    pub context: ContextId,
    pub name: String,
    pub routine: Routine<Nothing>,
    pub layout: Layout,
    pub variables: BTreeSet<Variable>,
    pub is_condition: bool,
    pub constants: BTreeMap<Slot, String>,
    live: Live,
    uses: Vec<usize>,
}

impl Body {
    pub fn new(
        context: ContextId,
        mut routine: Routine<Nothing>,
        table: &dyn Table,
        is_condition: bool,
        constants: &[Option<String>],
        others: &Others,
        sources: &Sources,
    ) -> Self {
        skip(&mut routine, table);
        risk(&mut routine, table, sources);
        let asked = guess(&mut routine, table, is_condition, sources);
        keep(&mut routine, &asked, table, others);
        raise(&mut routine, table, sources);
        watch(&mut routine);
        cut(&mut routine);
        thread(&mut routine);
        let layout = Layout::new(&routine, is_condition);
        let mut body = Self {
            context,
            name: names::routine(&routine.name, context),
            live: Live::new(&routine, &layout.order),
            uses: uses(&routine, &layout.order),
            variables: BTreeSet::new(),
            is_condition,
            constants: BTreeMap::new(),
            routine,
            layout,
        };
        let fixed = names::given(&body.routine).into_iter().zip(constants).filter(|(slot, _)| !is_changed(&body.routine, *slot));
        body.constants = fixed.filter_map(|(slot, value)| Some((slot, value.clone()?))).collect();
        let given: BTreeSet<_> = body.given().into_iter().map(Variable::Slot).collect();
        for leader in body.layout.leaders().collect::<Vec<_>>() {
            let live = body.live(leader);
            let is_kept =
                |variable: &Variable| !body.constants.keys().any(|slot| Variable::Slot(*slot) == *variable) && (leader != 0 || given.contains(variable));
            body.variables.extend(live.into_iter().filter(is_kept));
        }

        body
    }

    pub fn given(&self) -> Vec<Slot> {
        names::given(&self.routine).into_iter().filter(|slot| !self.constants.contains_key(slot)).collect()
    }

    pub fn new_cells(&self) -> impl Iterator<Item = Slot> {
        let routine = &self.routine;
        let is_shared = |parameter: &&Parameter| parameter.passing == Passing::Cell;
        let shared: BTreeSet<_> = routine.captures.iter().chain(&routine.parameters).filter(is_shared).map(|parameter| parameter.slot).collect();

        (0..routine.slots.len()).filter(move |slot| self.is_cell(*slot) && !shared.contains(slot) && self.live.has_slot(0, *slot))
    }

    pub fn functions(&self) -> BTreeSet<ContextId> {
        let steps = self.layout.order.iter().flat_map(|block| &self.routine.blocks[*block].steps);
        let mut functions = BTreeSet::new();
        for step in steps {
            let is_used = step.into.is_none_or(|into| self.uses[into] > 0);
            match &step.instruction {
                Instruction::New(Creation::Closure { function, .. }) if is_used => functions.extend([*function]),
                Instruction::New(Creation::Method { targets, .. }) if is_used => functions.extend(targets.iter().map(|(_, function)| *function)),
                _ => {}
            }
            functions.extend(step.instruction.operands().into_iter().filter_map(function));
        }

        functions.into_iter().map(|function: FunctionId| ContextId(function.0)).collect()
    }

    pub fn guesses(&self) -> Vec<(BlockId, Line)> {
        let is_unknown = |block: &BlockId| {
            let block = &self.routine.blocks[*block];

            block.steps.last().is_some_and(ends_a_block) || matches!(block.end, End::Exit(_) | End::Throw(_) | End::Suspend { .. })
        };
        let blocks = self.layout.order.iter().copied().filter(is_unknown);

        blocks.map(|block| (block, self.routine.blocks[block].line)).collect()
    }

    pub fn uses(&self, register: Register) -> usize {
        self.uses[register] + usize::from(self.variables.contains(&Variable::Register(register)))
    }

    pub fn is_cell(&self, slot: Slot) -> bool {
        self.live.is_cell(slot)
    }

    pub fn live(&self, block: BlockId) -> BTreeSet<Variable> {
        let registers = (0..self.routine.registers).filter(|register| self.live.has_register(block, *register)).map(Variable::Register);
        let slots = (0..self.routine.slots.len()).filter(|slot| self.live.has_slot(block, *slot)).map(Variable::Slot);

        registers.chain(slots).collect()
    }

    pub fn block_name(&self, block: BlockId) -> String {
        format!("{}_{block}", self.name)
    }

    pub fn variable_name(&self, variable: Variable) -> String {
        names::variable(&self.routine, variable)
    }
}

fn function(operand: &Operand) -> Option<FunctionId> {
    match operand {
        Operand::Function(function) => Some(*function),
        _ => None,
    }
}

fn uses(routine: &Routine<Nothing>, order: &[BlockId]) -> Vec<usize> {
    let mut uses = vec![0; routine.registers];
    for block in order.iter().map(|block| &routine.blocks[*block]) {
        for operand in block.steps.iter().flat_map(|step| step.instruction.operands()).chain(block.end.operands()) {
            if let Operand::Register(register) = operand {
                uses[*register] += 1;
            }
        }
    }

    uses
}
