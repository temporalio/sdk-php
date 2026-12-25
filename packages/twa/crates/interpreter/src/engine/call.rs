use super::execute::Flow;
use super::frame::{Activation, Arguments, Bound, Frame, Held};
use super::object::{Function, Object, Target, title};
use super::types::{function_title, hint_title};
use super::{Engine, Outcome};
use crate::value::{Array, Key, Name, Slot, Value, cell};
use std::cell::{Cell as Flag, RefCell};
use std::rc::Rc;
use twa_ir::graph::{Argument, FunctionId, Operand};
use twa_php::language::Mode;
use twa_php::late::{Callee, ClassReference, Passed};
use twa_php::rows::Relative;

impl Engine<'_> {
    pub fn prepare(&mut self, frame: &Frame, callee: &Callee) -> Outcome<Held> {
        let bound = match callee {
            Callee::Function(names) => {
                let bound = self.named_function(names)?;
                let is_direct = names.len() == 1 && ["call_user_func", "call_user_func_array"].iter().any(|name| names[0].eq_ignore_ascii_case(name));

                Bound { is_direct, ..bound }
            }
            Callee::Value(operand) => {
                let value = self.operand(frame, operand)?;
                let bound = self.called(&value)?;
                let names_class = match &value {
                    Value::Array(array) => matches!(array.get(&Key::Int(0)), Some(Value::Text(_))),
                    value => matches!(value, Value::Text(_)),
                };
                if names_class && bound.this.is_some() {
                    return Err(self.unknown("Call", "a call of a method with the name of its class"));
                }

                bound
            }
            Callee::Method { receiver, name } => {
                let receiver = self.operand(frame, receiver)?;
                let name = self.operand(frame, name)?;
                if let Value::Unknown(unknown) = &receiver {
                    return Err(self.unknown_value(unknown));
                }
                let Value::Text(text) = &name else { return Err(self.error("Method name must be a string")) };
                let name = String::from_utf8_lossy(text).into_owned();
                let Value::Object(object) = &receiver else {
                    return Err(self.error(format!("Call to a member function {name}() on {}", receiver.value_name())));
                };

                self.method_of(object, &name)?
            }
            Callee::ClassMethod { class, name } => {
                let forwards = matches!(class, ClassReference::Relative(_));
                let class = self.class_of(frame, class)?;
                let name = self.operand(frame, name)?;
                let Value::Text(text) = &name else { return Err(self.error("Method name must be a string")) };
                let name = String::from_utf8_lossy(text).into_owned();

                self.static_method(&class, &name, forwards)?
            }
            Callee::Above { .. } => unreachable!("only the binding makes this form"),
            Callee::ParentHook { property, is_set } => self.parent_hook(property, *is_set)?,
            Callee::New(class) => {
                let class = match class {
                    ClassReference::Relative(Relative::Late) => self.class_of(frame, class)?,
                    class => self.class_of(frame, class)?,
                };

                self.new_object(&class)?
            }
        };

        Ok(Held::Call(Box::new(bound)))
    }

    pub fn named_function(&mut self, names: &[Name]) -> Outcome<Bound> {
        for name in names {
            let lower: Name = name.to_ascii_lowercase().into();
            if let Some(function) = self.functions.get(&lower) {
                return Ok(Bound::plain(Target::User(function.clone())));
            }
            if self.library.function(&lower).is_some() {
                return Ok(Bound::plain(Target::Library(lower)));
            }
        }
        let name = &names[0];
        if names.iter().any(|name| is_internal("function", name)) {
            return Err(self.unknown("FunctionCall", format!("the library function {}", names.last().unwrap_or(name))));
        }

        Err(self.error(format!("Call to undefined function {name}()")))
    }

    pub fn is_by_reference(&self, bound: &Bound, position: usize, name: Option<&Name>) -> bool {
        match &bound.target {
            Target::User(function) => {
                let parameters = &function.signature.parameters;
                let found = match name {
                    Some(name) => parameters.iter().find(|parameter| parameter.name == *name),
                    None => parameters.get(position),
                };

                found.or(parameters.last().filter(|last| last.variadic)).is_some_and(|parameter| parameter.by_reference)
            }
            Target::Library(function) => {
                let Some(function) = self.library.function(function) else { return false };
                let parameters = &function.parameters;
                let found = match name {
                    Some(name) => parameters.iter().find(|parameter| parameter.name == &**name),
                    None => parameters.get(position),
                };

                found.or(parameters.last().filter(|last| last.is_variadic)).is_some_and(|parameter| parameter.by_reference)
            }
            Target::Magic(..) | Target::Property { .. } | Target::Nothing => false,
        }
    }

    pub fn pass(&mut self, frame: &mut Frame, target: &Operand, position: usize, name: Option<&Name>, passed: &Passed) -> Outcome<Held> {
        let Operand::Register(register) = target else { return Err(self.unknown("Argument", "no call")) };
        let Held::Call(bound) = &frame.registers[*register] else { return Err(self.unknown("Argument", "no call")) };
        let is_by_reference = self.is_by_reference(bound, position, name);
        if !is_by_reference {
            return match passed {
                Passed::Value(operand) | Passed::Result(operand) | Passed::Temporary(operand) | Passed::Spread(operand) => {
                    self.operand(frame, operand).map(Held::Value)
                }
                Passed::Place(place) => self.load(frame, place, Mode::Value),
            };
        }
        match passed {
            Passed::Spread(operand) => self.operand(frame, operand).map(Held::Value),
            Passed::Place(place) => self.refer(frame, place),
            Passed::Temporary(_) => Err(self.unknown("Argument", "a temporary value for a reference")),
            Passed::Result(operand) => {
                let held = self.held(frame, operand)?;
                if !matches!(held, Held::Cell(_)) {
                    self.note("Only variables should be passed by reference")?;
                }

                Ok(held)
            }
            Passed::Value(operand) => {
                let bound = bound.clone();
                self.operand(frame, operand)?;
                let (title, names) = self.described(&bound);
                let position = names.iter().position(|known| name.is_some_and(|name| **name == **known)).unwrap_or(position);
                let Some(label) = names.get(position) else { return Err(self.unknown("Argument", "a value for a list of references")) };

                Err(self.error(format!("{title}(): Argument #{} (${label}) could not be passed by reference", position + 1)))
            }
        }
    }

    fn described(&self, bound: &Bound) -> (String, Vec<String>) {
        match &bound.target {
            Target::User(function) => {
                let named = function.signature.parameters.iter().filter(|parameter| !parameter.variadic);
                let names = named.map(|parameter| parameter.name.to_string());

                (function_title(&function.owner, &function.name), names.collect())
            }
            Target::Library(name) => {
                let parameters = self.library.function(name).map_or(&[][..], |function| &function.parameters);

                (name.to_string(), parameters.iter().map(|parameter| parameter.name.to_string()).collect())
            }
            Target::Magic(_, name) => (name.to_string(), vec![]),
            Target::Property { .. } | Target::Nothing => (String::new(), vec![]),
        }
    }

    pub fn call(&mut self, frame: &mut Frame, target: &Operand, passed: &[Argument]) -> Outcome<Held> {
        let mut arguments = Arguments::default();
        let Operand::Register(register) = target else { return Err(self.unknown("Call", "no call")) };
        for argument in passed {
            let held = self.held(frame, argument.operand())?;
            match argument {
                Argument::Value(_) => arguments.positional.push(Some(held.into_slot())),
                Argument::Named(name, _) => arguments.named.push((name.clone(), held.into_slot())),
                Argument::Spread(_) => {
                    for (key, slot) in self.elements(&held.into_value(), "TypeError")? {
                        if let Held::Call(bound) = &frame.registers[*register]
                            && self.is_by_reference(bound, arguments.positional.len(), None)
                        {
                            return Err(self.unknown("Argument", "a spread for a reference"));
                        }
                        match key {
                            Value::Text(name) => arguments.named.push((String::from_utf8_lossy(&name).into(), slot)),
                            Value::Int(_) if arguments.named.is_empty() => arguments.positional.push(Some(slot)),
                            Value::Int(_) if self.bound.is_forwarded => return Err(self.error("Cannot use positional argument after named argument")),
                            Value::Int(_) => return Err(self.error("Cannot use positional argument after named argument during unpacking")),
                            _ => return Err(self.error("Keys must be of type int|string during argument unpacking")),
                        }
                    }
                }
            }
        }
        let Held::Call(mut bound) = std::mem::take(&mut frame.registers[*register]) else { return Err(self.unknown("Call", "no call")) };
        bound.is_direct &= !passed.is_empty() && passed.iter().all(|argument| matches!(argument, Argument::Value(_)));
        if let Some(created) = bound.created.clone() {
            self.invoke(*bound, arguments)?;
            created.is_destructed.set(false);

            return Ok(Held::Value(Value::Object(created)));
        }

        self.invoke(*bound, arguments)
    }

    pub fn invoke(&mut self, bound: Bound, mut arguments: Arguments) -> Outcome<Held> {
        match bound.target.clone() {
            Target::User(function) => {
                self.place_named(&function, &mut arguments)?;
                self.warn_deprecated(&function, &function.name)?;

                self.user_call(&function, bound, arguments)
            }
            Target::Library(name) => self.library_call(&name, arguments, bound.is_direct),
            Target::Magic(_, name) if name.contains('\0') => Err(self.unknown("MethodCall", "a name of a method with a zero byte")),
            Target::Magic(function, name) => {
                self.warn_deprecated(&function, &name)?;
                let mut list = Array::default();
                for slot in arguments.positional.into_iter().flatten() {
                    list.push(slot);
                }
                for (name, slot) in arguments.named {
                    list.insert(Key::text(name.as_bytes()), slot);
                }
                let arguments = Arguments::from(vec![Value::from(&*name), list.into()]);

                self.user_call(&function, bound, arguments)
            }
            Target::Property { owner, name, is_set } => self.plain_property(&bound, &format!("{owner}::${name}"), &name, is_set, arguments),
            Target::Nothing => match arguments.named.first() {
                Some((name, _)) => Err(self.error(format!("Unknown named parameter ${name}"))),
                None => Ok(Held::Empty),
            },
        }
    }

    fn place_named(&mut self, function: &Function, arguments: &mut Arguments) -> Outcome<()> {
        let parameters = &function.signature.parameters;
        let is_variadic = parameters.last().is_some_and(|last| last.variadic);
        let mut rest = vec![];
        for (name, slot) in std::mem::take(&mut arguments.named) {
            let Some(position) = parameters.iter().position(|parameter| parameter.name == name && !parameter.variadic) else {
                if !is_variadic {
                    return Err(self.error(format!("Unknown named parameter ${name}")));
                }
                if rest.iter().any(|(known, _)| *known == name) {
                    return Err(self.error(format!("Named parameter ${name} overwrites previous argument")));
                }
                rest.push((name, slot));
                continue;
            };
            if arguments.positional.len() <= position {
                arguments.positional.resize_with(position + 1, || None);
            }
            if arguments.positional[position].is_some() {
                return Err(self.error(format!("Named parameter ${name} overwrites previous argument")));
            }
            arguments.positional[position] = Some(slot);
        }
        arguments.named = rest;

        Ok(())
    }

    fn user_call(&mut self, function: &Rc<Function>, bound: Bound, arguments: Arguments) -> Outcome<Held> {
        let signature = function.signature.clone();
        let hides = |attribute: &twa_php::declaration::Attribute| attribute.name.eq_ignore_ascii_case("SensitiveParameter");
        if signature.parameters.iter().any(|parameter| parameter.attributes.iter().any(hides)) {
            return Err(self.unknown("Call", "a call with a hidden argument"));
        }
        let count = signature.parameters.len() - usize::from(signature.parameters.last().is_some_and(|last| last.variadic));
        let has_gap = arguments.positional.iter().any(Option::is_none);
        let activation = Rc::new(Activation {
            name: Some(function.name.clone()),
            function: Some(function.clone()),
            path: (!function.is_native).then(|| signature.path.clone()),
            line: Flag::new(signature.line),
            variables: Rc::default(),
            this: bound.this.clone(),
            scope: bound.scope.clone(),
            late: bound.late.clone(),
            arguments: RefCell::default(),
            named: arguments.named.clone(),
            closure: bound.closure.clone(),
            is_strict: signature.is_strict,
            is_hidden: false,
        });
        let is_forwarded = std::mem::take(&mut self.bound.is_forwarded);
        let is_strict = self.is_strict_now() && (!is_forwarded || self.bound.is_compiled_call);
        self.stack.push(activation.clone());
        let result = self.run_function(function, &bound, arguments, activation, count, has_gap, is_strict);
        self.stack.pop();

        self.settled(result, true)
    }

    #[allow(clippy::too_many_arguments)]
    fn run_function(
        &mut self,
        function: &Rc<Function>,
        bound: &Bound,
        arguments: Arguments,
        activation: Rc<Activation>,
        count: usize,
        has_gap: bool,
        is_strict: bool,
    ) -> Outcome<Held> {
        let mut frame = self.frame(function.id, activation.clone())?;
        for (capture, held) in function.routine.captures.iter().zip(&bound.captures) {
            if Some(capture.slot) == function.routine.receiver {
                continue;
            }
            let captured = match held {
                Held::Empty => None,
                Held::Cell(shared) => Some(shared.clone()),
                held => Some(cell(held.value())),
            };
            frame.bind(capture.slot, captured);
        }
        *activation.arguments.borrow_mut() = if has_gap {
            vec![Slot::Value(self.meet_value("a trace before the default values"))]
        } else {
            arguments.positional.iter().flatten().cloned().collect()
        };
        let given = arguments.positional.len();
        let expected = self.bound.watch.leave_target();
        self.receive(function, &frame, arguments, count, is_strict)?;
        self.bound.watch.enter_target(expected);
        self.watch_target(&frame, function.id);
        if has_gap {
            let values = frame.routine.parameters.iter().take(given.min(count)).filter_map(|parameter| frame.find(parameter.slot));
            *activation.arguments.borrow_mut() = values.map(|cell| Slot::Value(cell.borrow().clone())).collect();
        }
        if function.is_native && function.signature.attributes.iter().any(|attribute| &*attribute.name == "Native") {
            return self.native(function, &frame);
        }
        if frame.routine.is_coroutine {
            return self.new_generator(frame).map(Held::Value);
        }
        let flow = self.execute(&mut frame);
        drop(frame);

        match flow? {
            Flow::Return(held) => Ok(held),
            Flow::Suspend { .. } => Err(self.unknown("Yield", "a wait outside a generator")),
        }
    }

    fn receive(&mut self, function: &Rc<Function>, frame: &Frame, arguments: Arguments, count: usize, is_strict: bool) -> Outcome<()> {
        let signature = function.signature.clone();
        let mut positional = arguments.positional.into_iter();
        let given = positional.len();
        for (position, (parameter, passed)) in signature.parameters.iter().zip(&frame.routine.parameters).enumerate().take(count) {
            let slot = match positional.next().flatten() {
                Some(slot) => slot,
                None => match function.routine.parameters[position].default {
                    Some(default) => Slot::Value(self.evaluate_routine(default, frame.activation.scope.clone(), frame.activation.late.clone())?),
                    None => return Err(self.missing(function, position, given)),
                },
            };
            let slot = self.received(function, parameter, position, slot, is_strict)?;
            frame.bind(passed.slot, Some(slot));
        }
        if let (Some(parameter), Some(passed)) = (signature.parameters.get(count), frame.routine.parameters.get(count)) {
            let mut rest = Array::default();
            for (position, slot) in positional.enumerate() {
                let slot = self.received(function, parameter, count + position, slot.unwrap_or(Slot::Value(Value::Null)), is_strict)?;
                rest.push(if parameter.by_reference { Slot::Reference(slot) } else { Slot::Value(slot.borrow().clone()) });
            }
            for (name, slot) in arguments.named {
                let slot = self.received(function, parameter, count, slot, is_strict)?;
                rest.insert(Key::Text(name.as_bytes().into()), if parameter.by_reference { Slot::Reference(slot) } else { Slot::Value(slot.borrow().clone()) });
            }
            frame.bind(passed.slot, Some(cell(rest.into())));
        }

        Ok(())
    }

    fn received(
        &mut self,
        function: &Function,
        parameter: &twa_php::declaration::Parameter,
        position: usize,
        slot: Slot,
        is_strict: bool,
    ) -> Outcome<crate::value::Cell> {
        let shared = match (&slot, parameter.by_reference) {
            (Slot::Reference(shared), true) => shared.clone(),
            _ => cell(slot.value()),
        };
        drop(slot);
        let Some(hint) = &parameter.hint else { return Ok(shared) };
        let value = shared.borrow().clone();
        let name = value.value_name();
        let activation = self.stack.last().cloned();
        let (scope, late) = activation.map_or((None, None), |activation| (activation.scope.clone(), activation.late.clone()));
        let before = matches!((&value, hint), (Value::Object(_), _));
        match self.fit(value, hint, scope.as_ref(), late.as_ref(), is_strict)? {
            Some(value) => {
                if !before {
                    shared.replace(value);
                }

                Ok(shared)
            }
            None => {
                let label = if parameter.variadic { String::new() } else { format!(" (${})", parameter.name) };
                let title = match &function.owner {
                    Some(owner) if owner.contains('\0') => super::object::title(owner).to_owned(),
                    owner => function_title(owner, &function.name),
                };
                let (caller, hint) = (self.caller_text(function), hint_title(hint, scope.as_ref(), late.as_ref()));

                Err(self.type_error(format!("{title}(): Argument #{}{label} must be of type {hint}, {name} given{caller}", position + 1)))
            }
        }
    }

    fn caller(&self) -> Option<Rc<Activation>> {
        let visible: Vec<_> = self.stack.iter().filter(|activation| !activation.is_hidden).collect();

        visible.len().checked_sub(2).map(|position| visible[position].clone())
    }

    fn caller_text(&self, function: &Function) -> String {
        match self.caller() {
            Some(caller) if caller.path.is_some() && !function.is_native => {
                format!(", called in {} on line {}", caller.path.as_deref().unwrap_or_default(), caller.line.get())
            }
            _ => String::new(),
        }
    }

    fn missing(&mut self, function: &Function, position: usize, given: usize) -> crate::host::Stop {
        let title = function_title(&function.owner, &function.name);
        let parameters = &function.signature.parameters;
        let required = parameters.iter().rposition(|parameter| !parameter.is_optional && !parameter.variadic).map_or(0, |last| last + 1);
        if position < given {
            return self.throw("ArgumentCountError", format!("{title}(): Argument #{} (${}) not passed", position + 1, parameters[position].name));
        }
        let word = if required == parameters.len() { "exactly" } else { "at least" };
        let place = match self.caller() {
            Some(caller) if caller.path.is_some() => format!(" in {} on line {}", caller.path.as_deref().unwrap_or_default(), caller.line.get()),
            _ => String::new(),
        };

        self.throw("ArgumentCountError", format!("Too few arguments to function {title}(), {given} passed{place} and {word} {required} expected"))
    }

    fn library_call(&mut self, name: &Name, arguments: Arguments, is_direct: bool) -> Outcome<Held> {
        let library = self.library;
        let Some(function) = library.function(name) else { return Err(self.unknown("FunctionCall", format!("the library function {name}"))) };
        let mut positional = arguments.positional;
        let mut named = vec![];
        for (argument, slot) in arguments.named {
            let position = function.parameters.iter().position(|parameter| parameter.name == &*argument && !parameter.is_variadic);
            let Some(position) = position else {
                named.push((argument, slot));
                continue;
            };
            if positional.len() <= position {
                positional.resize_with(position + 1, || None);
            }
            if positional[position].is_some() {
                return Err(self.error(format!("Named parameter ${argument} overwrites previous argument")));
            }
            positional[position] = Some(slot);
        }
        if let Some((argument, _)) = named.first() {
            let is_variadic = function.parameters.last().is_some_and(|last| last.is_variadic);

            return Err(match is_variadic {
                true => self.unknown("NamedArgument", format!("a named argument for the rest of {name}")),
                false => self.error(format!("Unknown named parameter ${argument}")),
            });
        }
        let mut values: Vec<_> = positional.iter().map(|slot| slot.as_ref().map(Slot::value)).collect();
        if let Some(Value::Unknown(unknown)) = values.iter().flatten().find(|value| matches!(value, Value::Unknown(_))) {
            return Err(self.unknown_value(&unknown.clone()));
        }
        let (is_strict, caller) = (is_direct && self.is_strict_now(), self.stack.last().cloned());
        self.stack.push(Rc::new(Activation {
            name: Some(name.clone()),
            function: None,
            path: None,
            line: Flag::new(0),
            variables: Rc::default(),
            this: caller.as_ref().and_then(|caller| caller.this.clone()),
            scope: caller.as_ref().and_then(|caller| caller.scope.clone()),
            late: caller.as_ref().and_then(|caller| caller.late.clone()),
            arguments: RefCell::new(positional.iter().flatten().cloned().collect()),
            named: vec![],
            closure: None,
            is_strict,
            is_hidden: is_direct,
        }));
        let depth = self.stack.len();
        let result = (function.body)(self, &mut values);
        self.stack.truncate(depth - 1);
        for (position, (slot, value)) in positional.iter().zip(values).enumerate() {
            let parameter = function.parameters.get(position).or(function.parameters.last().filter(|last| last.is_variadic));
            if let (Some(Slot::Reference(shared)), Some(value), Some(true)) = (slot, value, parameter.map(|parameter| parameter.by_reference)) {
                self.assign_cell(shared, value)?;
            }
        }

        result.map(Held::Value)
    }

    pub fn invoke_method(&mut self, object: &Object, function: &Rc<Function>, arguments: Arguments) -> Outcome<Held> {
        let bound = Bound {
            this: (!function.flags.is_static).then(|| object.clone()),
            scope: function.scope.and_then(|scope| self.classes_by_id.get(&scope)).cloned(),
            late: Some(object.class.clone()),
            ..Bound::plain(Target::User(function.clone()))
        };

        self.invoke(bound, arguments)
    }

    pub fn call_method(&mut self, object: &Object, name: &str, arguments: Vec<Value>) -> Outcome<Value> {
        let Some(function) = object.class.method(name).cloned() else {
            return Err(self.error(format!("Call to undefined method {}::{name}()", title(&object.class.name))));
        };

        self.invoke_method(object, &function, arguments.into()).map(Held::into_value)
    }

    pub fn call_value(&mut self, value: &Value, arguments: Arguments) -> Outcome<Value> {
        let bound = self.callable(value)?;
        for (position, slot) in arguments.positional.iter().enumerate() {
            if matches!(slot, Some(Slot::Value(_))) && self.is_by_reference(&bound, position, None) {
                if bound.closure.is_some() {
                    return Err(self.unknown("Argument", "a value for a reference of a closure"));
                }
                let (title, names) = self.described(&bound);
                let label = names.get(position).or(names.last()).cloned().unwrap_or_default();
                self.warn(format!("{title}(): Argument #{} (${label}) must be passed by reference, value given", position + 1))?;
            }
        }

        self.invoke(bound, arguments).map(Held::into_value)
    }

    pub fn evaluate_routine(&mut self, id: FunctionId, scope: Option<Rc<super::object::Class>>, late: Option<Rc<super::object::Class>>) -> Outcome<Value> {
        let activation = Rc::new(Activation {
            name: None,
            function: None,
            path: scope.as_ref().and_then(|scope| scope.path()),
            line: Flag::new(0),
            variables: Rc::default(),
            this: None,
            scope,
            late,
            arguments: RefCell::default(),
            named: vec![],
            closure: None,
            is_strict: self.compiled[id.0 as usize].signature.is_strict,
            is_hidden: true,
        });
        self.stack.push(activation.clone());
        let result = self.frame(id, activation).and_then(|mut frame| self.execute(&mut frame));
        self.stack.pop();
        match result? {
            Flow::Return(held) => match held.into_value() {
                Value::Unknown(unknown) => Err(self.unknown_value(&unknown)),
                value => Ok(value),
            },
            Flow::Suspend { .. } => Err(self.unknown("Yield", "a wait in a constant")),
        }
    }
}

pub fn is_internal(kind: &str, name: &str) -> bool {
    let name = name.to_ascii_lowercase();

    include_str!("names.txt").lines().any(|line| {
        let mut words = line.split(' ');

        words.next() == Some(kind) && words.nth(1) == Some(&name)
    })
}
