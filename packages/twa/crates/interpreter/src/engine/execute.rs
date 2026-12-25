use super::bound::graph::Bond;
use super::frame::{Activation, Frame, Held, closure_object};
use super::object::{self, Class, Closure, Function, Target, title};
use super::property::word;
use super::{DEPTH_LIMIT, Engine, Outcome, STEP_LIMIT};
use crate::host::Stop;
use crate::value::{Name, Object, Unknown, Value};
use std::cell::RefCell;
use std::rc::Rc;
use twa_ir::graph::{Creation, End, FunctionId, Link, Operand, Reach};
use twa_ir::live::Dead;
use twa_php::declaration::Visibility;
use twa_php::language::{Mode, Operator, function_of};
use twa_php::late::{Block, Instruction, Late, Routine, Step};

pub enum Flow {
    Return(Held),
    Suspend { value: Held, key: Option<Value>, delegates: bool },
}

impl Engine<'_> {
    pub fn frame(&mut self, id: FunctionId, activation: Rc<Activation>) -> Outcome<Frame> {
        if self.stack.len() > DEPTH_LIMIT {
            return Err(self.unknown("Limit", "the depth of the calls"));
        }
        let bond = self.bond(id, &activation);
        let routine = bond.as_ref().map_or_else(|| self.compiled[id.0 as usize].routine.clone(), |bond| bond.ready.routine.clone());
        let dead = bond.as_ref().map_or_else(|| self.dead(id), |bond| bond.ready.dead.clone());

        self.frame_of(id, routine, dead, bond, activation)
    }

    pub fn frame_of(
        &mut self,
        id: FunctionId,
        routine: Rc<Routine>,
        dead: Rc<Vec<Dead>>,
        bond: Option<Rc<Bond>>,
        activation: Rc<Activation>,
    ) -> Outcome<Frame> {
        let is_own = activation.variables.borrow().cells.is_empty();
        let mut places = vec![];
        for name in &routine.slots {
            let mut variables = activation.variables.borrow_mut();
            let entry = variables.cells.entry(name.clone());
            places.push(entry.index());
            entry.or_default();
        }
        let frame = Frame {
            id,
            bond,
            step: 0,
            dead,
            registers: vec![Held::Empty; routine.registers],
            routine,
            activation,
            places: (!is_own).then_some(places),
            block: 0,
            silenced: vec![],
        };
        if let (Some(slot), Some(this)) = (frame.routine.receiver, frame.activation.this.clone()) {
            frame.require(slot).replace(Value::Object(this));
        }

        Ok(frame)
    }

    pub fn execute(&mut self, frame: &mut Frame) -> Outcome<Flow> {
        let routine = frame.routine.clone();
        loop {
            let block = &routine.blocks[frame.block];
            let result = self.block(frame, block);
            let result = if result.is_err() { self.settled(result, false) } else { result };
            if let Some(level) = result.is_err().then(|| frame.silenced.first().copied()).flatten() {
                frame.silenced.clear();
                self.restore(level);
            }
            match (result, block.handler) {
                (Ok(None), _) => {}
                (Ok(Some(flow)), _) => {
                    if let Flow::Return(held) = &flow {
                        self.watch_exit(frame, Ok(held), block.line);
                    }

                    return Ok(flow);
                }
                (Err(Stop::Thrown(error)), Some(handler)) => enter_handler(frame, handler, error),
                (Err(stop), _) => {
                    self.watch_exit(frame, Err(&stop), block.line);
                    while frame.registers.pop().is_some() {}

                    return Err(stop);
                }
            }
        }
    }

    fn block(&mut self, frame: &mut Frame, block: &Block) -> Outcome<Option<Flow>> {
        let dead = frame.dead.clone();
        let dead = &dead[frame.block];
        for register in &dead.at_entry {
            frame.registers[*register] = Held::Empty;
        }
        for (position, (step, dead)) in block.steps.iter().zip(&dead.after_step).enumerate() {
            frame.step = position;
            frame.activation.line.set(step.line);
            self.count()?;
            self.is_changing = is_change(&step.instruction);
            self.watch(frame, position, step.line);
            let was_quiet = self.enter_quiet(frame);
            let held = self.step(frame, step);
            self.bound.watch.is_quiet = was_quiet;
            if let Err(stop) = &held {
                self.watch_raise(frame, position, stop, step.line);
            }
            let held = held?;
            self.is_changing = false;
            let is_store = matches!(step.instruction, Instruction::Store(..) | Instruction::Bind(..));
            if is_store && object::is_doomed() && step.into.is_some_and(|into| !dead.contains(&into)) {
                return Err(self.unknown("Assignment", "a destructor before the use of the assigned value"));
            }
            if let Some(into) = step.into {
                frame.registers[into] = held;
            }
            for register in dead {
                frame.registers[*register] = Held::Empty;
            }
            self.settled(Ok(()), is_store || matches!(step.instruction, Instruction::Unset(_)))?;
        }
        frame.activation.line.set(block.line);
        self.count()?;

        self.watch(frame, block.steps.len(), block.line);
        let result = self.end(frame, &block.end);
        if let Err(stop) = &result {
            self.watch_raise(frame, block.steps.len(), stop, block.line);
        }

        result
    }

    fn count(&mut self) -> Outcome<()> {
        self.steps += 1;
        if self.steps > STEP_LIMIT {
            return Err(self.unknown("Limit", "the number of steps"));
        }

        Ok(())
    }

    fn end(&mut self, frame: &mut Frame, end: &End) -> Outcome<Option<Flow>> {
        match end {
            End::Jump(next) => frame.block = *next,
            End::Branch { condition, then, otherwise } => {
                let condition = self.operand(frame, condition)?;
                frame.block = if self.truth(&condition)? { *then } else { *otherwise };
            }
            End::Suspend { value, key, delegates, .. } => {
                let value = self.held(frame, value)?;
                let key = key.as_ref().map(|key| self.operand(frame, key)).transpose()?;

                return Ok(Some(Flow::Suspend { value, key, delegates: *delegates }));
            }
            End::Return(value) => {
                let held = self.held(frame, value)?;

                return self.finish_return(frame, held).map(|held| Some(Flow::Return(held)));
            }
            End::Throw(value) => {
                let value = self.operand(frame, value)?;

                return Err(match &value {
                    Value::Object(object) if object.class.is_named("Throwable") => Stop::Thrown(value),
                    Value::Unknown(unknown) => self.unknown_value(unknown),
                    Value::Object(_) => self.error("Cannot throw objects that do not implement Throwable"),
                    _ => self.error("Can only throw objects"),
                });
            }
            End::Exit(value) => {
                let value = self.operand(frame, value)?;
                if let Value::Text(text) = &value {
                    self.write(text)?;
                } else if matches!(value, Value::Object(_) | Value::Array(_)) {
                    return Err(self.unknown("Exit", "a value that is not a text or a number"));
                }

                return Err(Stop::Exit);
            }
        }

        Ok(None)
    }

    fn step(&mut self, frame: &mut Frame, step: &Step) -> Outcome<Held> {
        if let Some(bond) = frame.bond.clone() {
            return self.bound_step(frame, &bond, step);
        }

        self.run_step(frame, step)
    }

    pub fn run_step(&mut self, frame: &mut Frame, step: &Step) -> Outcome<Held> {
        match &step.instruction {
            Instruction::Load(place, row) => match Mode::of(row) {
                Some(mode) => self.load(frame, place, mode),
                None => Err(self.unknown("Load", &*row.name)),
            },
            Instruction::Store(place, value) => {
                let is_property = matches!(place.links.last(), Some(Link::Field(_)));
                let early = if is_property { Some(self.held(frame, value)?) } else { None };
                let links = self.links(frame, place)?;
                let value = early.map_or_else(|| self.held(frame, value), Ok)?.into_value();

                self.store(frame, place, links, value).map(Held::Value)
            }
            Instruction::Refer(place) => self.refer(frame, place),
            Instruction::Bind(place, cell) => {
                let held = self.held(frame, cell)?;

                self.bind(frame, place, held)
            }
            Instruction::Unset(place) => self.unset(frame, place).map(|()| Held::Empty),
            Instruction::Compute(row, operands) => match (Operator::of(row), function_of(row)) {
                (Some(Operator::Throwable), _) => self.new_error(frame, operands),
                (Some(operator), _) => self.compute(frame, operator, operands),
                (None, Some((function, written))) => self.function_row(frame, function, written, operands),
                (None, None) => Err(self.unknown("Compute", &*row.name)),
            },
            Instruction::New(creation) => self.create(frame, creation),
            Instruction::Call(target, arguments) => self.call(frame, target, arguments),
            Instruction::Unknown { kind, reason, reach } => self.meet_unknown(kind, reason, reach),
            Instruction::Late(late) => self.late(frame, late),
        }
    }

    fn meet_unknown(&mut self, kind: &str, reason: &str, reach: &Reach<Late>) -> Outcome<Held> {
        match reach {
            Reach::Nothing => {
                let (_, line) = self.place();

                Ok(Held::Value(Value::Unknown(Rc::new(Unknown { line, kind: kind.into(), reason: reason.into() }))))
            }
            Reach::Values(_) | Reach::Places(..) | Reach::Frame => Err(self.unknown(kind, reason)),
        }
    }

    pub fn create(&mut self, frame: &mut Frame, creation: &Creation) -> Outcome<Held> {
        let Creation::Closure { function: id, captures } = creation else {
            return Err(self.unknown("New", "a creation of a bound graph"));
        };
        let mut held = vec![];
        for capture in captures {
            held.push(match capture {
                Operand::Slot(slot) => Held::Value(self.slot(frame, *slot)?),
                operand => self.held(frame, operand)?,
            });
        }
        let activation = frame.activation.clone();
        let scope = activation.scope.clone();
        let function = self.function(*id, scope.as_ref());
        let this = activation.this.clone().filter(|_| !function.flags.is_static);
        for (capture, held) in function.routine.captures.iter().zip(&mut held) {
            if Some(capture.slot) == function.routine.receiver {
                *held = Held::Empty;
            }
        }
        let closure = Closure {
            late: this.as_ref().map(|this| this.class.clone()).or_else(|| activation.late.clone()),
            target: Target::User(Rc::new(function)),
            this,
            scope,
            captures: held,
            is_from_callable: false,
        };
        let class = self.known_class("Closure")?;

        Ok(Held::Value(Value::Object(closure_object(class, closure))))
    }

    pub fn function(&self, id: FunctionId, scope: Option<&Rc<Class>>) -> Function {
        let compiled = &self.compiled[id.0 as usize];

        Function {
            name: compiled.routine.name.clone(),
            id,
            flags: compiled.signature.flags,
            scope: scope.map(|scope| scope.id),
            owner: scope.map(|scope| scope.name.clone()),
            is_native: compiled.signature.path.is_empty(),
            statics: RefCell::default(),
            routine: compiled.routine.clone(),
            signature: compiled.signature.clone(),
        }
    }

    pub fn late(&mut self, frame: &mut Frame, late: &Late) -> Outcome<Held> {
        match late {
            Late::Prepare(callee) => self.prepare(frame, callee),
            Late::Pass { target, position, name, passed } => self.pass(frame, target, *position, name.as_ref(), passed),
            Late::Constant(names) => self.constant(names).map(Held::Value),
            Late::ClassConstant { class, name } => self.class_constant_of(frame, class, name).map(Held::Value),
            Late::InstanceOf(value, classes) => self.instance_of(frame, value, classes),
            Late::Clone(object) => {
                let object = self.operand(frame, object)?;

                self.clone_object(&object).map(Held::Value)
            }
            Late::Callable(target) => self.callable_of(frame, target),
            Late::Iterate(iteration, passed, _) => self.iterate(frame, *iteration, passed),
            Late::Declare(declaration, operand) => {
                let value = operand.as_ref().map(|operand| self.operand(frame, operand)).transpose()?;

                self.declare(declaration, value).map(|()| Held::Empty)
            }
            Late::Give(_) | Late::Call(_) => unreachable!("only the binding makes these forms"),
            Late::Evaluate(inclusion, operand) => {
                let value = self.operand(frame, operand)?;

                self.evaluate(frame, *inclusion, &value)
            }
            Late::Access { .. } => Err(self.unknown("Access", "a bound access")),
            Late::Result(value) => {
                let held = self.held(frame, value)?;

                self.returned(frame, held)
            }
        }
    }

    pub fn destroy_doomed(&mut self) -> Outcome<()> {
        self.settled(Ok(()), true)
    }

    pub fn settled<T>(&mut self, result: Outcome<T>, is_exact: bool) -> Outcome<T> {
        let mut result = result;
        if matches!(result, Err(Stop::Unknown(_) | Stop::Fatal)) {
            return result;
        }
        loop {
            let doomed = object::doomed();
            if doomed.is_empty() {
                return result;
            }
            for object in doomed {
                match self.destruct(&object) {
                    Ok(()) => {}
                    Err(Stop::Thrown(_)) if !is_exact || result.is_err() => return Err(self.unknown("MethodCall", "an exception of a destructor")),
                    Err(stop) => result = Err(stop),
                }
            }
        }
    }

    pub fn destruct(&mut self, object: &Object) -> Outcome<()> {
        object.is_destructed.set(true);
        if let Some(generator) = object.generator() {
            return self.abandon(&generator);
        }
        let Some(method) = object.class.method("__destruct").cloned() else { return Ok(()) };
        if method.flags.visibility != Visibility::Public {
            return self.hidden_destructor(object, &method);
        }

        self.invoke_method(object, &method, vec![].into()).map(drop)
    }

    fn hidden_destructor(&mut self, object: &Object, method: &Rc<Function>) -> Outcome<()> {
        if self.is_method_visible(method, self.scope().as_ref()) {
            return self.invoke_method(object, method, vec![].into()).map(drop);
        }
        let message = format!("Call to {} {}::__destruct() from {}", word(method.flags.visibility), title(&object.class.name), self.scope_text());
        if !self.is_ending {
            return Err(self.error(message));
        }

        self.report_at(2, &format!("{message} during shutdown ignored"), &"Unknown".into(), 0)
    }

    pub fn known_class(&mut self, name: &str) -> Outcome<Rc<Class>> {
        match self.find_class(name, false)? {
            Some(class) => Ok(class),
            None => Err(self.unknown("Class", format!("the class {name}"))),
        }
    }

    pub fn name_of(&mut self, value: &Value) -> Outcome<Name> {
        if let Value::Array(_) = value {
            return Err(self.unknown("Variable", "an array as a name"));
        }
        let text = self.text_of(value)?;

        Ok(String::from_utf8_lossy(&text).into())
    }
}

fn is_change(instruction: &Instruction) -> bool {
    match instruction {
        Instruction::Store(place, _) | Instruction::Refer(place) | Instruction::Bind(place, _) | Instruction::Unset(place) => !place.links.is_empty(),
        Instruction::Load(place, row) => !place.links.is_empty() && matches!(Mode::of(row), Some(Mode::Update | Mode::Step)),
        Instruction::Compute(row, _) => matches!(Operator::of(row), Some(Operator::Increment | Operator::Decrement)),
        _ => false,
    }
}

pub fn enter_handler(frame: &mut Frame, handler: usize, error: Value) {
    if let Some(register) = frame.routine.blocks[handler].error {
        frame.registers[register] = error.into();
    }
    frame.block = handler;
}
