use super::execute::{Flow, enter_handler};
use super::frame::{Activation, Frame, Held};
use super::object::{Function, Inner, Instance};
use super::{Engine, Outcome};
use crate::host::Stop;
use crate::value::{Array, Object, Slot, Value};
use std::cell::{Cell as Flag, RefCell};
use std::rc::Rc;
use twa_ir::graph::End;

enum Delegate {
    Items(Rc<Array>, usize),
    Object(Object),
}

#[derive(Default)]
struct Current {
    value: Held,
    key: Value,
    delegate: Option<Delegate>,
    returned: Option<Value>,
}

pub struct Generator {
    frame: RefCell<Option<Frame>>,
    current: RefCell<Current>,
    largest: Flag<i64>,
    is_started: Flag<bool>,
    is_moved: Flag<bool>,
    is_running: Flag<bool>,
    is_followed: Flag<bool>,
    pub shares: bool,
    pub function: Option<Rc<Function>>,
}

enum Input {
    Value(Value),
    Error(Value),
}

impl Generator {
    pub fn needs_end(&self) -> bool {
        self.is_started.get() && self.frame.borrow().is_some()
    }

    pub fn is_done(&self) -> bool {
        !self.is_running.get() && self.frame.borrow().is_none()
    }

    pub fn activation(&self) -> Option<Rc<Activation>> {
        self.frame.borrow().as_ref().map(|frame| frame.activation.clone())
    }
}

impl Engine<'_> {
    pub fn new_generator(&mut self, frame: Frame) -> Outcome<Value> {
        let class = self.known_class("Generator")?;
        let shares = frame.activation.function.as_ref().is_some_and(|function| function.signature.returns_reference);
        let function = frame.activation.function.clone();
        let generator = Generator {
            function,
            frame: RefCell::new(Some(frame)),
            current: RefCell::default(),
            largest: Flag::new(-1),
            is_started: Flag::new(false),
            is_moved: Flag::new(false),
            is_running: Flag::new(false),
            is_followed: Flag::new(false),
            shares,
        };

        Ok(Value::Object(Instance::create(class, vec![], Inner::Generator(Rc::new(generator)))))
    }

    fn check_free(&mut self, generator: &Generator) -> Outcome<()> {
        if generator.is_running.get() {
            return Err(self.error("Cannot resume an already running generator"));
        }

        Ok(())
    }

    fn begin(&mut self, generator: &Generator) -> Outcome<()> {
        self.check_free(generator)?;
        if generator.is_started.replace(true) {
            return Ok(());
        }

        self.run_generator(generator, None)
    }

    fn proceed(&mut self, generator: &Generator, input: Input) -> Outcome<()> {
        self.check_free(generator)?;
        if generator.is_done() {
            return Ok(());
        }
        generator.is_moved.set(true);
        let delegate = generator.current.borrow_mut().delegate.take();
        let result = match delegate {
            None => Ok(Some(input)),
            Some(delegate) => {
                generator.is_running.set(true);
                let depth = self.stack.len();
                self.stack.extend(generator.activation());
                let result = self.pass_on(generator, delegate, input);
                let result = self.settled(result, false);
                self.stack.truncate(depth);
                generator.is_running.set(false);

                result
            }
        };
        match result {
            Ok(None) => Ok(()),
            Ok(Some(input)) => self.run_generator(generator, Some(input)),
            Err(Stop::Thrown(error)) => self.run_generator(generator, Some(Input::Error(error))),
            Err(stop) => Err(stop),
        }
    }

    fn pass_on(&mut self, generator: &Generator, delegate: Delegate, input: Input) -> Outcome<Option<Input>> {
        match (&delegate, input) {
            (Delegate::Items(..), Input::Error(error)) => return Ok(Some(Input::Error(error))),
            (Delegate::Items(..), Input::Value(_)) => {}
            (Delegate::Object(object), input) => match (object.generator(), input) {
                (Some(inner), input) => self.proceed(&inner, input)?,
                (None, Input::Error(error)) => return Ok(Some(Input::Error(error))),
                (None, Input::Value(_)) => {
                    self.call_iterator(object, "next")?;
                }
            },
        }

        self.follow(generator, delegate).map(|result| result.map(Input::Value))
    }

    fn follow(&mut self, generator: &Generator, delegate: Delegate) -> Outcome<Option<Value>> {
        match delegate {
            Delegate::Items(array, position) => {
                let Some((key, slot)) = array.items.get_index(position) else { return Ok(Some(Value::Null)) };
                let (key, value) = (key.value(), slot.value());
                let mut current = generator.current.borrow_mut();
                (current.key, current.value) = (key, Held::Value(value));
                current.delegate = Some(Delegate::Items(array, position + 1));
            }
            Delegate::Object(object) => {
                if let Some(inner) = object.generator() {
                    if inner.is_done() {
                        let returned = inner.current.borrow().returned.clone();

                        return match returned {
                            Some(value) => Ok(Some(value)),
                            None => Err(self.throw("ClosedGeneratorException", "Generator yielded from aborted, no return value available")),
                        };
                    }
                    let (key, value) = (inner.current.borrow().key.clone(), inner.current.borrow().value.clone());
                    let mut current = generator.current.borrow_mut();
                    (current.key, current.value) = (key, value);
                    current.delegate = Some(Delegate::Object(object));

                    return Ok(None);
                }
                let valid = self.call_iterator(&object, "valid")?.into_value();
                if !self.truth(&valid)? {
                    return Ok(Some(Value::Null));
                }
                let value = self.call_iterator(&object, "current")?;
                let key = self.call_iterator(&object, "key")?.into_value();
                let mut current = generator.current.borrow_mut();
                (current.key, current.value) = (key, value);
                current.delegate = Some(Delegate::Object(object));
            }
        }

        Ok(None)
    }

    fn delegate(&mut self, generator: &Generator, value: &Value) -> Outcome<Option<Value>> {
        let delegate = match value {
            Value::Array(array) => Delegate::Items(array.clone(), 0),
            Value::Object(object) if object.class.is_named("Traversable") => match object.generator() {
                Some(inner) => {
                    if std::ptr::eq(&*inner, generator) || inner.is_running.get() {
                        return Err(self.error("Impossible to yield from the Generator being currently run"));
                    }
                    if inner.is_done() && inner.current.borrow().returned.is_none() {
                        return Err(self.error("Generator passed to yield from was aborted without proper return and is unable to continue"));
                    }
                    if !inner.is_done() && inner.is_followed.replace(true) {
                        return Err(self.unknown("YieldFrom", "a generator with two consumers"));
                    }
                    self.begin(&inner)?;

                    Delegate::Object(object.clone())
                }
                None => match self.iterator_of(value, "")? {
                    super::iterate::Iterator::Object { object, .. } => match object.generator() {
                        Some(_) => return self.delegate(generator, &Value::Object(object)),
                        None => Delegate::Object(object),
                    },
                    _ => return Ok(Some(Value::Null)),
                },
            },
            Value::Unknown(unknown) => return Err(self.unknown_value(unknown)),
            _ => return Err(self.error("Can use \"yield from\" only with arrays and Traversables")),
        };

        self.follow(generator, delegate)
    }

    fn run_generator(&mut self, generator: &Generator, input: Option<Input>) -> Outcome<()> {
        let Some(mut frame) = generator.frame.borrow_mut().take() else { return Ok(()) };
        generator.is_running.set(true);
        self.stack.push(frame.activation.clone());
        let result = self.advance_generator(generator, &mut frame, input);
        self.stack.pop();
        generator.is_running.set(false);
        match result {
            Ok(true) => {
                generator.frame.replace(Some(frame));

                Ok(())
            }
            result => {
                let mut current = generator.current.borrow_mut();
                (current.value, current.key) = (Held::Empty, Value::Null);
                drop(current);
                drop(frame);

                result.map(drop)
            }
        }
    }

    fn advance_generator(&mut self, generator: &Generator, frame: &mut Frame, input: Option<Input>) -> Outcome<bool> {
        let mut input = input;
        loop {
            let thrown = match input.take() {
                None => None,
                Some(Input::Value(value)) => {
                    resume_at(frame, value);

                    None
                }
                Some(Input::Error(error)) => Some(error),
            };
            if let Some(error) = thrown {
                match frame.routine.blocks[frame.block].handler {
                    Some(handler) => enter_handler(frame, handler, error),
                    None => return Err(Stop::Thrown(error)),
                }
            }
            match self.execute(frame)? {
                Flow::Return(held) => {
                    generator.current.borrow_mut().returned = Some(held.into_value());

                    return Ok(false);
                }
                Flow::Suspend { value, key, delegates: false } => {
                    if generator.shares && matches!(value, Held::Value(_)) {
                        self.note("Only variable references should be yielded by reference")?;
                    }
                    let key = match key {
                        Some(key) => {
                            if let Value::Int(number) = key
                                && number > generator.largest.get()
                            {
                                generator.largest.set(number);
                            }

                            key
                        }
                        None => {
                            generator.largest.set(generator.largest.get().wrapping_add(1));

                            Value::Int(generator.largest.get())
                        }
                    };
                    let mut current = generator.current.borrow_mut();
                    (current.value, current.key) = (value, key);

                    return Ok(true);
                }
                Flow::Suspend { value, .. } => match self.delegate(generator, &value.into_value()) {
                    Ok(None) => return Ok(true),
                    Ok(Some(value)) => input = Some(Input::Value(value)),
                    Err(Stop::Thrown(error)) => input = Some(Input::Error(error)),
                    Err(stop) => return Err(stop),
                },
            }
        }
    }

    pub fn abandon(&mut self, generator: &Generator) -> Outcome<()> {
        let Some(mut frame) = generator.frame.borrow_mut().take() else { return Ok(()) };
        generator.current.take();
        let is_error = |held: &Held| matches!(held, Held::Value(Value::Object(object)) if object.class.is_named("Throwable"));
        if frame.registers.iter().any(is_error) {
            return Err(self.unknown("Yield", "an abandoned generator with an exception that waits"));
        }
        let Some(next) = frame.routine.blocks[frame.block].abandon else { return Ok(()) };
        frame.block = next;
        self.stack.push(frame.activation.clone());
        let result = self.execute(&mut frame);
        self.stack.pop();
        match result? {
            Flow::Return(_) => Ok(()),
            Flow::Suspend { .. } => Err(self.unknown("Yield", "a yield in the finally of an abandoned generator")),
        }
    }

    pub fn generator_current(&mut self, generator: &Generator) -> Outcome<Held> {
        self.begin(generator)?;

        Ok(generator.current.borrow().value.clone())
    }

    pub fn generator_method(&mut self, object: &Object, name: &str, argument: Option<Value>) -> Outcome<Value> {
        let Some(generator) = object.generator() else { return Err(self.unknown("Yield", "a generator without a state")) };
        if generator.is_followed.get() && !generator.is_done() && ["next", "send", "throw"].contains(&name) {
            return Err(self.unknown("YieldFrom", "a generator with two consumers"));
        }
        match name {
            "rewind" => {
                self.begin(&generator)?;
                if generator.is_moved.get() {
                    return Err(self.throw("Exception", "Cannot rewind a generator that was already run"));
                }
            }
            "valid" => {
                self.begin(&generator)?;

                return Ok(Value::Bool(!generator.is_done()));
            }
            "current" => return self.generator_current(&generator).map(Held::into_value),
            "key" => {
                self.begin(&generator)?;

                return Ok(generator.current.borrow().key.clone());
            }
            "next" => {
                if generator.is_started.get() {
                    self.proceed(&generator, Input::Value(Value::Null))?;
                } else {
                    self.begin(&generator)?;
                    self.proceed(&generator, Input::Value(Value::Null))?;
                }
            }
            "send" => {
                self.begin(&generator)?;
                self.proceed(&generator, Input::Value(argument.unwrap_or(Value::Null)))?;

                return Ok(generator.current.borrow().value.value());
            }
            "throw" => {
                let error = argument.unwrap_or(Value::Null);
                self.begin(&generator)?;
                if generator.is_done() {
                    return Err(Stop::Thrown(error));
                }
                self.proceed(&generator, Input::Error(error))?;

                return Ok(generator.current.borrow().value.value());
            }
            "getreturn" => {
                self.begin(&generator)?;
                let returned = generator.current.borrow().returned.clone();

                return match returned {
                    Some(value) => Ok(value),
                    None => Err(self.throw("Exception", "Cannot get return value of a generator that hasn't returned")),
                };
            }
            _ => return Err(self.unknown("Yield", format!("the method {name} of a generator"))),
        }

        Ok(Value::Null)
    }
}

fn resume_at(frame: &mut Frame, value: Value) {
    let routine = frame.routine.clone();
    if let End::Suspend { into, next, .. } = &routine.blocks[frame.block].end {
        frame.registers[*into] = Held::Value(value);
        frame.block = *next;
    }
}

impl From<Slot> for Held {
    fn from(slot: Slot) -> Self {
        match slot {
            Slot::Value(value) => Self::Value(value),
            Slot::Reference(cell) => Self::Cell(cell),
        }
    }
}
