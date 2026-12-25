use super::language::{Facts, Language, Resolution};
use super::machine::Machine;
use super::observer::{Snapshot, Spot};
use super::state::State;
use super::table::{Fact, Values};
use crate::engine::{Action, ContextId, Domain, Flow, Form, Outcome, Point, Way, Work};
use crate::graph::{BlockId, Constant, End, Instruction, Key, Nothing, Operand, Place, Site, Step};
use crate::value::{Content, Source, Value};
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

const ENTRY: u32 = u32::MAX;

impl<'b, L: Language> Values<'b, L> {
    fn machine<'a>(&'a mut self, at: Point<'_, L::Late>, part: usize, state: &'a mut State, work: &'a mut Work<Fact>) -> Machine<'a, 'b, L> {
        Machine { values: self, state, work, context: at.context, site: at.site(part), count: 0, raised: None, foreign_writes: 0 }
    }

    fn steps(&mut self, at: Point<'_, L::Late>, form: &Form<L::Late>, state: &State, work: &mut Work<Fact>) -> Vec<Step<Nothing>> {
        let step = match form {
            Form::Ready(step) => return vec![step.clone()],
            Form::Late(step) => step,
        };
        let key = self.contexts.key(at.context);
        let (function, class) = (key.function, key.class.clone());
        let language = self.language;
        let mut state = state.clone();
        let machine = RefCell::new(self.machine(at, 0, &mut state, work));
        let read = |operand: &Operand| machine.borrow_mut().read(operand);
        let asked = RefCell::new(BTreeSet::new());
        let field = |operand: &Operand, key: &Key| {
            asked.borrow_mut().insert(key.clone());

            machine.borrow_mut().read_field(operand, key)
        };
        let place = |place: &Place<Nothing>| machine.borrow_mut().peek(place);
        let facts = Facts { function, class: class.as_ref(), read: &read, field: &field, place: &place };
        let resolution = language.resolve(step, &facts, at.flow.routine.registers);
        self.record.asked.insert((at.context, at.block, at.step), asked.into_inner());
        match resolution {
            Resolution::NoFacts => vec![],
            Resolution::Steps(steps) => {
                self.record.resolved.insert((at.context, at.block, at.step), steps.clone());

                steps
            }
        }
    }

    fn name_error(&mut self, at: Point<'_, L::Late>, state: &mut State, work: &mut Work<Fact>) {
        let Some(register) = at.flow.routine.blocks[at.block].error else { return };
        let Some(error) = state.registers.get(&register).filter(|error| error.name.is_none()).cloned() else { return };
        let mut machine = self.machine(at, 0, state, work);
        machine.site = Site { step: ENTRY, ..machine.site };
        let error = machine.settle(error);
        state.registers.insert(register, error);
    }

    fn observe(&self, at: Point<'_, L::Late>, part: usize, state: &State, action: Result<&Step<Nothing>, &End>) {
        let Some(observer) = &self.observer else { return };
        let mut observer = observer.borrow_mut();
        let spot = Spot { context: at.context, site: at.site(part), line: at.line };
        let view = Snapshot { values: self, state, context: at.context };
        match action {
            Ok(step) => observer.step(spot, step, &view),
            Err(end) => observer.end(spot, end, &view),
        }
    }

    fn run_part(
        &mut self,
        at: Point<'_, L::Late>,
        part: usize,
        action: Result<&Step<Nothing>, &End>,
        state: &mut State,
        work: &mut Work<Fact>,
        raised: &mut Option<State>,
    ) -> bool {
        self.observe(at, part, state, action);
        let mut machine = self.machine(at, part, state, work);
        let continues = match action {
            Ok(step) => machine.run_step(step, raised),
            Err(end) => machine.run_end(end, raised),
        };
        if !continues {
            self.record.stops.insert((at.context, at.site(part)));
        }
        self.escape_lost(work);

        continues
    }
}

impl<L: Language> Machine<'_, '_, L> {
    fn run_step(&mut self, step: &Step<Nothing>, raised: &mut Option<State>) -> bool {
        let warns = self.warns(&step.instruction);
        if warns {
            self.run_error_handler();
            self.add_raised(raised);
        }
        let before = changes_in_parts(&step.instruction).then(|| self.state.clone());
        let continues = self.run(step);
        if let (Some(before), Some(_)) = (before, &self.raised) {
            for state in [before, self.state.clone()] {
                self.join_raised(raised, State { error: Value::default(), ..state });
            }
        }
        if warns && matches!(step.instruction, Instruction::Compute(..)) {
            self.run_error_handler();
        }
        self.add_raised(raised);

        continues
    }

    fn run_end(&mut self, end: &End, raised: &mut Option<State>) -> bool {
        let continues = self.finish(end);
        self.add_raised(raised);

        continues
    }

    fn add_raised(&mut self, raised: &mut Option<State>) {
        if let Some(state) = self.raised.take() {
            self.join_raised(raised, state);
        }
    }

    pub(super) fn give_back(&mut self, value: &Value) {
        self.add_exit(value, Fact::Returned(self.context));
    }

    fn add_exit(&mut self, value: &Value, fact: Fact) {
        let is_result = matches!(fact, Fact::Returned(_));
        let own = self.values.cut(value, if is_result { Source::Returned(self.context) } else { Source::Raised(self.context) });
        let context = self.values.contexts.get_mut(self.context);
        let exit = if is_result { &mut context.returned } else { &mut context.raised };
        let is_new = exit.is_none();
        if exit.get_or_insert_default().widen(&own, self.values.limits.is_wide, &mut self.values.lost) || is_new {
            self.work.wake(&fact);
        }
        self.work.read(Fact::Exposed(self.context));
        if self.values.contexts.get(self.context).is_outside {
            self.escape([value.clone()]);
        }
    }

    fn take(&mut self, way: Way, target: Option<BlockId>, flow: &Flow<L::Late>, block: BlockId) -> bool {
        match (way, target) {
            (Way::Then | Way::Otherwise, _) => {
                let End::Branch { condition, .. } = &flow.routine.blocks[block].end else { return true };
                let value = self.read(condition);
                let truth = way == Way::Then;

                let is_open = value.content.has(&Constant::Bool(truth)) && value.name.is_none_or(|name| self.learn(name, truth));
                if is_open {
                    self.values.record.sides.insert((self.context, block, truth));
                }

                is_open
            }
            (Way::Error, None) => {
                let error = self.state.error.clone();
                self.add_exit(&error, Fact::Raised(self.context));

                false
            }
            (Way::Abandon, _) => {
                if let Some(into) = flow.routine.blocks[block].end.written() {
                    self.state.registers.remove(&into);
                }

                true
            }
            (Way::Jump | Way::Resume | Way::Return | Way::Error, _) => target.is_some(),
        }
    }
}

impl<L: Language> Domain for Values<'_, L> {
    type Late = L::Late;
    type State = State;
    type Fact = Fact;

    fn flow(&mut self, context: ContextId) -> Rc<Flow<L::Late>> {
        self.flow_of(self.contexts.key(context).function)
    }

    fn entry(&mut self, at: Point<'_, L::Late>, work: &mut Work<Fact>) -> State {
        self.current = at.context;
        let routine = &at.flow.routine;
        let inputs = self.contexts.get(at.context).inputs.clone();
        let mut state = State { slots: vec![Value::constant(Constant::Absent); routine.slots.len()], ..State::default() };
        let slots = routine.captures.iter().chain(&routine.parameters).map(|parameter| parameter.slot);
        let has_receiver = inputs.len() > routine.captures.len() + routine.parameters.len();
        let receiver = has_receiver.then_some(routine.receiver);
        for (slot, value) in receiver.into_iter().chain(slots.map(Some)).zip(inputs) {
            if let Some(slot) = slot {
                state.slots[slot] = value;
            }
        }
        let mut machine = self.machine(at, 0, &mut state, work);
        machine.site = Site { block: ENTRY, ..machine.site };
        for slot in 0..machine.state.slots.len() {
            if let Some(name) = machine.values.language.global_slot(at.flow.function, slot) {
                machine.state.slots[slot] = machine.global(&name);
            }
            machine.slot(slot);
        }

        state
    }

    fn step(&mut self, at: Point<'_, L::Late>, action: Action<'_, L::Late>, state: &mut State, work: &mut Work<Fact>) -> Outcome<State> {
        self.current = at.context;
        if at.step == 0 {
            self.name_error(at, state, work);
        }
        let mut raised = None;
        let continues = match action {
            Action::End(end) => self.run_part(at, 0, Err(end), state, work, &mut raised),
            Action::Step(form) => {
                let steps = self.steps(at, form, state, work);
                self.is_apart = steps.iter().any(|step| matches!(&step.instruction, Instruction::Compute(row, _) if self.language.is_apart(row)));
                let continues = !steps.is_empty() && steps.iter().enumerate().all(|(part, step)| self.run_part(at, part, Ok(step), state, work, &mut raised));
                self.is_apart = false;

                continues
            }
        };

        Outcome { raised, continues }
    }

    fn edge(&mut self, at: Point<'_, L::Late>, way: Way, target: Option<BlockId>, state: &State, work: &mut Work<Fact>) -> Option<State> {
        self.current = at.context;
        let mut state = state.clone();
        let mut machine = self.machine(at, usize::try_from(ENTRY).expect("a part of 32 bits"), &mut state, work);
        let is_open = machine.take(way, target, at.flow, at.block);
        self.escape_lost(work);
        let target = target.filter(|_| is_open)?;
        let error = std::mem::take(&mut state.error);
        state.prune(target, &at.flow.live, &self.names);
        if let Some(register) = at.flow.routine.blocks[target].error.filter(|_| way == Way::Error) {
            let error = self.machine(at, usize::try_from(ENTRY).expect("a part of 32 bits"), &mut state, work).settle(error);
            state.registers.insert(register, error);
        }
        state.refine(self.language);

        Some(state)
    }

    fn join(&mut self, state: &mut State, other: &State, work: &mut Work<Fact>) -> bool {
        let has_changed = state.widen(other, self.limits.is_wide, &mut self.lost);
        self.escape_lost(work);

        has_changed
    }

    fn finish(&mut self, work: &mut Work<Fact>) {
        let released = Content::atoms_of(self.released.iter().cloned());
        self.escape(vec![Value::new(released)], false, work);
        self.escape_lost(work);
    }
}

fn changes_in_parts(instruction: &Instruction<Nothing>) -> bool {
    match instruction {
        Instruction::Store(place, _) => place.links.len() > 1,
        Instruction::Refer(place) | Instruction::Bind(place, _) => !place.links.is_empty(),
        _ => false,
    }
}
