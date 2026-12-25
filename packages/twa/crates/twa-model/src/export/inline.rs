use super::arguments::Given;
use super::call::Call;
use super::own;
use super::raise::quiet;
use super::rename::Rename;
use super::sources::Sources;
use crate::entry;
use crate::table::Table;
use std::collections::BTreeMap;
use twa_ir::engine::ContextId;
use twa_ir::graph::{Base, Block, BlockId, End, FunctionId, Instruction, LIBRARY, Line, Link, Nothing, Operand, Passing, Place, Register, Routine, Slot, Step};
use twa_ir::values::{Bound, BoundRoutine, CallSite};

const CALL: &str = "Call";
const NO_FUNCTION: &str = "Error";
const WRONG_ARGUMENTS: &str = "TypeError";
pub(super) const NO_CONTEXT: FunctionId = FunctionId(u32::MAX);

pub(super) struct Inline<'a> {
    pub bound: &'a Bound,
    table: &'a dyn Table,
    pub sources: &'a mut Sources,
    pub routine: Routine<Nothing>,
    pub current: BlockId,
    chain: Vec<ContextId>,
    pub coroutines: BTreeMap<Register, (ContextId, Vec<Given>)>,
}

pub(super) struct Copied<'a> {
    pub own: &'a BoundRoutine,
    registers: usize,
    blocks: usize,
    slots: Vec<Operand>,
    exit: Option<(Register, BlockId)>,
    call: Option<Line>,
}

pub(super) fn inline<'a>(bound: &'a Bound, context: ContextId, table: &'a dyn Table, sources: &'a mut Sources) -> Routine<Nothing> {
    let source = &bound.routine(context).routine;
    let routine = Routine { registers: 0, blocks: vec![empty(0, None)], ..source.clone() };
    let mut inline = Inline { bound, table, sources, routine, current: 0, chain: vec![], coroutines: BTreeMap::new() };
    let entry = inline.place(context, (0..source.slots.len()).map(Operand::Slot).collect(), None, None, None);
    inline.routine.blocks[0].end = End::Jump(entry);

    inline.routine
}

impl<'a> Inline<'a> {
    fn place(&mut self, context: ContextId, slots: Vec<Operand>, handler: Option<BlockId>, exit: Option<(Register, BlockId)>, call: Option<Line>) -> BlockId {
        let own = self.bound.routine(context);
        let copied = Copied { own, registers: self.routine.registers, blocks: self.routine.blocks.len(), slots, exit, call };
        self.routine.registers += own.routine.registers;
        for block in &own.routine.blocks {
            let handler = block.handler.map(|handler| handler + copied.blocks).or(handler);
            let line = self.source(&copied, block.line);
            self.routine.blocks.push(Block { error: block.error.map(|error| error + copied.registers), ..empty(line, handler) });
        }
        self.chain.push(context);
        for (id, block) in own.routine.blocks.iter().enumerate().filter(|(id, _)| own.reached[*id]) {
            self.current = copied.blocks + id;
            let site = |step| CallSite { block: id, step };
            if (0..).zip(&block.steps).all(|(index, step)| self.step(&copied, site(index), step)) {
                self.end(&copied, &block.end, self.routine.blocks[copied.blocks + id].line);
            }
        }
        self.chain.pop();

        copied.blocks
    }

    fn source(&mut self, copied: &Copied<'a>, line: Line) -> Line {
        let name = &copied.own.routine.name;
        match (self.table.file(copied.own.key.function), copied.call) {
            (Some(file), _) => self.sources.number(format!("{file}:{line} in {name}")),
            (None, Some(call)) => call,
            (None, None) if line == entry::LINE => self.sources.number(format!("the start of {name}")),
            (None, None) => self.sources.number(format!("{name}:{line}")),
        }
    }

    fn step(&mut self, copied: &Copied<'a>, site: CallSite, step: &Step<Nothing>) -> bool {
        let line = self.source(copied, step.line);
        if let Instruction::Call(target, arguments) = &step.instruction
            && let Some(contexts) = copied.own.calls.get(&site)
        {
            let into = step.into.map_or_else(|| self.register(), |into| into + copied.registers);
            let call = Call { site, target, arguments, into, line };

            return self.dispatch(copied, &call, contexts);
        }
        if is_refused(&copied.own.routine, site)
            && let Some(class) = self.refused(&step.instruction)
        {
            return self.refuse(class, line);
        }
        let into = step.into.map(|into| into + copied.registers);
        let mut instruction = self.rename(copied).instruction(&step.instruction);
        if let Instruction::Unknown { kind, .. } = &mut instruction
            && **kind == *LIBRARY
            && copied.own.outside.contains_key(&site)
        {
            *kind = CALL.into();
        }
        if !copied.own.raises.contains(&site) {
            make_quiet(&mut instruction);
        }
        self.push(into, instruction, line);

        true
    }

    fn refused(&self, instruction: &Instruction<Nothing>) -> Option<&'static str> {
        match instruction {
            Instruction::Call(Operand::Constant(_), _) => Some(NO_FUNCTION),
            Instruction::Call(..) => Some(WRONG_ARGUMENTS),
            Instruction::Compute(row, _) => self.table.refused(row),
            _ => None,
        }
    }

    fn refuse(&mut self, class: &str, line: Line) -> bool {
        let error = self.register();
        self.push(Some(error), own::compute(&own::given("Throwable({0}, Opaque, Null)"), vec![Operand::text(class)]), line);
        self.push(Some(error), own::placed(Operand::Register(error), self.sources.text(line)), line);
        self.routine.blocks[self.current].end = End::Throw(Operand::Register(error));

        false
    }

    pub fn enter(&mut self, context: ContextId, given: &[Given], into: Register, line: Line) -> bool {
        let callee = &self.bound.routine(context).routine;
        if self.chain.contains(&context) {
            return self.cut(&format!("the recursion of {} at", callee.name), line);
        }
        let slots = self.bind(callee, given, line);
        let current = self.current;
        let handler = self.routine.blocks[current].handler;
        self.routine.blocks.push(empty(line, handler));
        let next = self.routine.blocks.len() - 1;
        let entry = self.place(context, slots, handler, Some((into, next)), Some(line));
        self.routine.blocks[current].end = End::Jump(entry);
        self.current = next;

        true
    }

    fn bind(&mut self, callee: &Routine<Nothing>, given: &[Given], line: Line) -> Vec<Operand> {
        let mut slots = vec![];
        for slot in 0..callee.slots.len() {
            let own = given.iter().find(|given| given.slot == slot);
            if let Some(Given { passing: Passing::Value, value, .. }) = own
                && !is_changed(callee, slot)
            {
                slots.push(value.clone());
                continue;
            }
            let new = self.slot(&callee.slots[slot]);
            let place = Place::slot(new);
            match own {
                Some(Given { passing: Passing::Cell, value, .. }) => self.push(None, Instruction::Bind(place, value.clone()), line),
                Some(Given { value, .. }) => {
                    self.push(None, Instruction::Unset(place.clone()), line);
                    self.push(None, Instruction::Store(place, value.clone()), line);
                }
                None => self.push(None, Instruction::Unset(place), line),
            }
            slots.push(Operand::Slot(new));
        }

        slots
    }

    fn end(&mut self, copied: &Copied<'a>, end: &End, line: Line) {
        let mut end = self.rename(copied).end(end);
        match (&end, copied.exit) {
            (End::Return(value), Some((into, next))) => {
                let value = if *value == Operand::ABSENT { Operand::NULL } else { value.clone() };
                self.push(Some(into), own::compute(own::COPY, vec![value]), line);
                end = End::Jump(next);
            }
            (End::Suspend { value, delegates: true, into, next, .. }, _) => {
                let started = if let Operand::Register(register) = value { self.coroutines.get(register).cloned() } else { None };
                let is_entered = match started {
                    Some((context, given)) => self.enter(context, &given, *into, line),
                    None => self.cut("a delegation to an unknown generator at", line),
                };
                if !is_entered {
                    return;
                }
                end = End::Jump(*next);
            }
            _ => {}
        }
        self.routine.blocks[self.current].end = end;
    }

    pub fn rename<'c>(&self, copied: &'c Copied<'a>) -> Rename<'c>
    where
        'a: 'c,
    {
        Rename { registers: copied.registers, blocks: copied.blocks, slots: &copied.slots, own: copied.own, bound: self.bound }
    }

    pub fn push(&mut self, into: Option<Register>, instruction: Instruction<Nothing>, line: Line) {
        self.routine.blocks[self.current].steps.push(Step { into, instruction, line });
    }

    pub fn register(&mut self) -> Register {
        self.routine.registers += 1;

        self.routine.registers - 1
    }

    fn slot(&mut self, name: &str) -> Slot {
        let slot = self.routine.slots.len();
        let is_used = self.routine.slots.iter().any(|own| **own == *name);
        self.routine.slots.push(if is_used { format!("{name}_{slot}").into() } else { name.into() });

        slot
    }

    pub fn cut(&mut self, reason: &str, line: Line) -> bool {
        let reason = format!("{reason} {}", self.sources.text(line));
        self.push(None, own::compute(own::CUT, vec![Operand::text(reason)]), line);

        false
    }
}

fn is_refused(routine: &Routine<Nothing>, site: CallSite) -> bool {
    let block = &routine.blocks[site.block];

    site.step + 1 == block.steps.len() && matches!(block.end, End::Exit(Operand::ABSENT))
}

fn make_quiet(instruction: &mut Instruction<Nothing>) {
    if let Instruction::Compute(row, _) | Instruction::Load(_, row) = instruction
        && row.can_throw
    {
        *row = quiet(row);
    }
}

pub(super) fn is_changed(routine: &Routine<Nothing>, slot: Slot) -> bool {
    let is_own = |place: &Place<Nothing>| matches!(place.base, Base::Slot(own) if own == slot) && !matches!(place.links.first(), Some(Link::Field(_)));

    routine.blocks.iter().flat_map(|block| &block.steps).any(|step| match &step.instruction {
        Instruction::Store(place, _) | Instruction::Refer(place) | Instruction::Bind(place, _) | Instruction::Unset(place) => is_own(place),
        _ => false,
    })
}

pub(super) fn empty(line: Line, handler: Option<BlockId>) -> Block<Nothing> {
    Block { steps: vec![], end: End::Exit(Operand::ABSENT), line, handler, error: None, abandon: None }
}
