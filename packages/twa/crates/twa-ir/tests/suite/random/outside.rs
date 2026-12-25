use super::interpret::{Coroutine, Interpreter, Run, Stop};
use super::snapshots::Frame;
use super::value::{ABSENT, Real};
use std::collections::BTreeMap;
use twa_ir::graph::{Argument, Constant, FunctionId, Key, Name, Passing, Site};

enum Given {
    Value(Real),
    Named(Name, Real),
}

impl Interpreter<'_> {
    pub fn any(&mut self) -> Real {
        match self.numbers.below(10) {
            0 => Real::Constant(Constant::Null),
            1 => Real::bool(true),
            2 => Real::bool(false),
            3 | 4 => Real::Constant(Constant::text(["x", "y", "z"][self.numbers.below(3)])),
            5 => Real::Object(self.thing(None, "Out")),
            6 => Real::Array(BTreeMap::from([(Key::text("x"), Real::Constant(Constant::Int(1)))]), 0),
            7 if !self.outside.is_empty() => {
                let value = self.numbers.pick(&self.outside).clone();

                if matches!(value, Real::Cell(_) | Real::Array(..) | Real::Constant(Constant::Absent)) || value.is_mark() { Real::bool(true) } else { value }
            }
            _ => Real::Constant(Constant::Int(i64::try_from(self.numbers.below(12)).unwrap())),
        }
    }

    pub fn error(&mut self) -> Stop {
        Stop::Raised(Real::Object(self.thing(None, "Out")))
    }

    pub fn is_later(&self, value: &Real) -> bool {
        matches!(value, Real::Object(id) if &*self.things[*id].class == "Promise")
    }

    pub fn unknown(&mut self, given: Vec<Real>) -> Run<Real> {
        self.outside.extend(given);
        for _ in 0..self.numbers.below(4) {
            self.act()?;
        }
        if self.numbers.is_one_of(5) {
            return Err(self.error());
        }

        Ok(self.any())
    }

    fn act(&mut self) -> Run<()> {
        if self.outside.is_empty() {
            return Ok(());
        }
        let mut value = self.numbers.pick(&self.outside).clone();
        for _ in 0..self.numbers.below(3) {
            let inner: Vec<Real> = match &value {
                Real::Array(items, _) => items.values().cloned().collect(),
                Real::Object(id) | Real::Cell(id) => self.things[*id].fields.values().cloned().collect(),
                _ => vec![],
            };
            if inner.is_empty() {
                break;
            }
            value = self.numbers.pick(&inner).clone();
        }
        let result = match &value {
            Real::Object(id) if self.method(*id).is_some() && self.numbers.is_one_of(2) => self.run_given(&value),
            Real::Object(id) => {
                let key = Key::text(["x", "y"][self.numbers.below(2)]);
                let new = self.any();
                self.things[*id].fields.insert(key, new);

                return Ok(());
            }
            Real::Cell(id) => {
                let new = self.any();
                self.things[*id].fields.insert(Key::Content, new);

                return Ok(());
            }
            Real::Coroutine(id) => self.finish(*id),
            Real::Function(_) | Real::Closure(..) | Real::Method(..) => self.run_given(&value),
            Real::Constant(_) | Real::Array(..) => return Ok(()),
        };
        self.outside.push(value);
        match result {
            Ok(value) => self.outside.push(value),
            Err(Stop::Raised(error)) if self.numbers.is_one_of(2) => {
                self.outside.push(error.clone());

                return Err(Stop::Raised(error));
            }
            Err(Stop::Raised(error)) => self.outside.push(error),
            Err(Stop::End) => return Err(Stop::End),
        }

        Ok(())
    }

    fn run_given(&mut self, target: &Real) -> Run<Real> {
        let function = match target {
            Real::Function(function) | Real::Closure(_, function) | Real::Method(_, function) => Some(*function),
            Real::Object(id) => self.method(*id),
            _ => None,
        };
        let Some(function) = function else { return Ok(ABSENT) };
        let routine = self.program.routines[&function].clone();
        let mut arguments = vec![];
        for parameter in &routine.parameters {
            arguments.push(match parameter.default {
                Some(default) if self.numbers.is_one_of(2) => self.default(default)?,
                _ => self.any(),
            });
        }

        self.enter(target, function, arguments, None)
    }

    fn method(&self, id: usize) -> Option<FunctionId> {
        self.program.methods.first().copied().filter(|_| &*self.things[id].class == "A")
    }

    pub fn each(&mut self, given: &[Real]) -> Run<Real> {
        let mut pending = given.to_vec();
        let mut seen = 0;
        while let Some(value) = pending.pop() {
            seen += 1;
            if seen > 20 {
                break;
            }
            match &value {
                Real::Array(items, _) => pending.extend(items.values().cloned()),
                Real::Object(id) | Real::Cell(id) => pending.extend(self.things[*id].fields.values().cloned()),
                Real::Coroutine(id) => {
                    let result = self.finish(*id)?;
                    self.outside.push(result);
                }
                Real::Function(_) | Real::Closure(..) | Real::Method(..) => {
                    for _ in 0..self.numbers.below(3) {
                        let result = self.run_given(&value)?;
                        self.outside.push(result);
                    }
                }
                Real::Constant(_) => {}
            }
        }

        Ok(self.any())
    }

    fn enter(&mut self, target: &Real, function: FunctionId, arguments: Vec<Real>, site: Option<Site>) -> Run<Real> {
        let fields = target.thing().map(|id| self.things[id].fields.clone()).unwrap_or_default();
        let (receiver, captures) = match target {
            Real::Method(..) => (fields.get(&Key::Int(0)).cloned(), vec![]),
            Real::Object(_) => (Some(target.clone()), vec![]),
            _ => (None, fields.into_values().collect()),
        };
        let slots = self.slots(function, receiver, &captures, arguments);
        if !self.program.routines[&function].is_coroutine {
            return self.run(function, slots);
        }
        let Some(site) = site else {
            return self.run(function, slots);
        };
        let id = self.thing(Some(site), "coroutine");
        self.coroutines.insert(id, Coroutine::Waiting(function, slots));

        Ok(Real::Coroutine(id))
    }

    fn finish(&mut self, id: usize) -> Run<Real> {
        let done = match std::mem::replace(self.coroutines.get_mut(&id).unwrap(), Coroutine::Running) {
            Coroutine::Running => return Err(Stop::End),
            Coroutine::Done(result) => result,
            Coroutine::Waiting(function, slots) => match self.run(function, slots) {
                Ok(value) => Ok(value),
                Err(Stop::Raised(error)) => Err(error),
                Err(Stop::End) => return Err(Stop::End),
            },
        };
        self.coroutines.insert(id, Coroutine::Done(done.clone()));

        done.map_err(Stop::Raised)
    }

    pub fn wait(&mut self, value: &Real) -> Run<Real> {
        let waiting: Vec<_> = self.coroutines.iter().filter(|(_, coroutine)| matches!(coroutine, Coroutine::Waiting(..))).map(|(id, _)| *id).collect();
        if !waiting.is_empty() && self.numbers.is_one_of(2) {
            let id = *self.numbers.pick(&waiting);
            if let Err(Stop::End) = self.finish(id) {
                return Err(Stop::End);
            }
        }
        if self.numbers.is_one_of(2)
            && let Err(Stop::End) = self.act()
        {
            return Err(Stop::End);
        }
        if let Real::Coroutine(id) = value {
            return self.finish(*id);
        }
        if !self.is_later(value) {
            self.outside.push(value.clone());
        }
        if self.numbers.is_one_of(4) { Err(self.error()) } else { Ok(self.any()) }
    }

    pub fn call(&mut self, target: &Real, arguments: &[Argument], site: Site, frame: &Frame) -> Run<Real> {
        let mut given = vec![];
        for argument in arguments {
            let value = self.read(argument.operand(), frame)?;
            match argument {
                Argument::Value(_) => given.push(Given::Value(value)),
                Argument::Named(name, _) => given.push(Given::Named(name.clone(), value)),
                Argument::Spread(_) => {
                    if let Real::Array(items, _) = value {
                        given.extend(items.into_values().map(Given::Value));
                    }
                }
            }
        }
        match target {
            Real::Function(function) | Real::Closure(_, function) | Real::Method(_, function) => {
                let arguments = self.bind(*function, given)?;

                self.enter(target, *function, arguments, Some(site))
            }
            Real::Object(_) | Real::Coroutine(_) => {
                let given = given.into_iter().map(|given| match given {
                    Given::Value(value) | Given::Named(_, value) => value,
                });

                self.unknown(given.chain([target.clone()]).collect())
            }
            Real::Constant(_) | Real::Array(..) | Real::Cell(_) => Err(self.error()),
        }
    }

    fn default(&mut self, function: FunctionId) -> Run<Real> {
        let slots = self.slots(function, None, &[], vec![]);

        self.run(function, slots)
    }

    fn bind(&mut self, function: FunctionId, given: Vec<Given>) -> Run<Vec<Real>> {
        let routine = self.program.routines[&function].clone();
        let mut bound = vec![];
        for (position, parameter) in routine.parameters.iter().enumerate() {
            let name = &routine.slots[parameter.slot];
            let own = given.iter().enumerate().find_map(|(index, given)| match given {
                Given::Named(own, value) if own == name => Some(value.clone()),
                Given::Value(value) if index == position => Some(value.clone()),
                Given::Named(..) | Given::Value(_) => None,
            });
            let mut value = own.unwrap_or(ABSENT);
            if parameter.is_variadic {
                let mut items = BTreeMap::new();
                let mut next = 0;
                for (index, given) in given.iter().enumerate() {
                    match given {
                        Given::Value(value) if index >= position => {
                            items.insert(Key::Int(next), value.clone());
                            next += 1;
                        }
                        Given::Named(own, value) if !routine.slots.contains(own) => drop(items.insert(Key::text(own), value.clone())),
                        Given::Named(..) | Given::Value(_) => {}
                    }
                }
                value = Real::Array(items, next);
            }
            if parameter.passing == Passing::Value {
                value = self.dereference(value)?;
            }
            if value == ABSENT {
                let Some(default) = parameter.default else { return Err(self.error()) };
                value = self.default(default)?;
            }
            bound.push(value);
        }

        Ok(bound)
    }
}
