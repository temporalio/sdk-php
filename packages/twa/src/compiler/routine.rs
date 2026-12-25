use super::closures::Literal;
use super::flow::falls_through;
use super::{CONSTRUCTOR, Compiler, NULL, WORKFLOW_OBJECT, unsupported};
use crate::ast::{At, Function, Node, Shape};
use crate::compiler::statements::demand_body;
use crate::error::Result;
use crate::routine::{Frame, Link, Place, Routine};
use crate::start::initializes;
use crate::tla;
use crate::types::{Environment, Type};
use serde_json::Value;
use std::rc::Rc;

pub(super) struct Initialization<'c> {
    pub(super) class: &'c str,
    pub(super) handler: &'c Rc<Function>,
    pub(super) arguments: &'c [Value],
    pub(super) constructs: bool,
    pub(super) swallows: bool,
    pub(super) wraps: bool,
}

impl<'a> Compiler<'a> {
    pub(super) fn routine(
        &mut self,
        environment: Rc<Environment>,
        creator: Option<&Rc<Frame>>,
        exports: bool,
        binds_this: bool,
        initialization: Option<&Initialization>,
    ) -> Result<String> {
        let function = environment.function.clone();
        demand_body(&environment.class, &function, &function.at)?;
        let outer = (self.block.take(), std::mem::take(&mut self.catch), std::mem::take(&mut self.pure), std::mem::take(&mut self.loops));

        let entry = self.block_at(&environment, &function.at);
        let index = self.routines.len();
        let context = (std::mem::replace(&mut self.routine, index), std::mem::take(&mut self.looping), std::mem::take(&mut self.spinning));
        self.routines.push(Routine::new(entry.clone()));
        self.block = Some(entry.clone());
        let link = if creator.is_some() { Link::Creator } else { Link::None };
        let frame = Rc::new(Frame { exports, ..Frame::new(environment, index, link, creator.cloned()) });

        let mut names = if binds_this { vec!["this".to_string()] } else { vec![] };
        names.extend(self.captures(&function, creator)?);
        names.extend(function.parameters.iter().map(|parameter| parameter.name.clone()));
        for (position, name) in names.into_iter().enumerate() {
            let slot = self.routines[index].slot(&name, Some(format!("p{}", position + 1)));
            let is_cell = function.refers(&name);
            frame.slots.borrow_mut().insert(name, Place { is_cell, ..Place::new(slot) });
        }
        self.share_variables(&frame, &function.at)?;

        let mut runs = true;
        if let Some(initialization) = initialization {
            self.hydrate_arguments(initialization, &frame)?;
            if initialization.constructs {
                runs = self.initialize(initialization, &frame)?;
                let main = self.next(&frame, &function.at);
                self.finish("main", vec![("next", tla::string(&main))], &[&main], &main, &function.at)?;
            }
        }
        let dispatch = initialization.filter(|_| !function.is_generator()).map(|initialization| (self.next(&frame, &function.at), initialization));
        if let Some((root, _)) = &dispatch {
            self.catch = root.clone();
        }
        if runs {
            self.body(&frame, &function.at)?;
        }
        if let Some((root, initialization)) = dispatch {
            self.dispatch_error(root, initialization, &frame, &function.at)?;
        }
        (self.block, self.catch, self.pure, self.loops) = outer;
        (self.routine, self.looping, self.spinning) = context;

        Ok(format!("New_{entry}"))
    }

    pub(super) fn body(&mut self, frame: &Rc<Frame>, at: &At) -> Result<()> {
        let function = frame.environment.function.clone();
        self.statements(&function.body, frame)?;
        if function.shape != Shape::Arrow {
            self.leave(None, falls_through(&function.body), frame, at)?;
        }

        Ok(())
    }

    fn initialize(&mut self, initialization: &Initialization, frame: &Rc<Frame>) -> Result<bool> {
        let Some(constructor) = self.project.method(initialization.class, CONSTRUCTOR)? else {
            return Ok(true);
        };
        let mut values = vec![];
        let gets_arguments = initializes(&constructor);
        let environment = if gets_arguments {
            let environment = self.entry_environment(initialization.class, &constructor, initialization.arguments)?;
            environment.input.replace(frame.environment.input.borrow().clone());
            environment
        } else {
            self.types.call(initialization.class, &constructor, &[], &frame.environment)?
        };
        if gets_arguments {
            for (parameter, given) in constructor.parameters.iter().zip(&initialization.handler.parameters) {
                values.push((parameter.name.clone(), self.read(&given.name, frame, &given.at)?));
            }
            let handler = self.entry_method(initialization.class, &initialization.handler.name)?;
            if self.rejects_untyped_object(&handler, &constructor, frame)? {
                return Ok(false);
            }
        }
        self.inline(environment, &values, None, frame, &initialization.handler.at, Link::Call)?;

        Ok(true)
    }

    pub(super) fn captures(&self, function: &Function, creator: Option<&Rc<Frame>>) -> Result<Vec<String>> {
        let Some(creator) = creator else {
            return Ok(vec![]);
        };
        let mut names = match function.shape {
            Shape::Arrow => variables(function).into_iter().filter(|name| self.is_defined(name, creator)).collect(),
            _ => function.uses.iter().map(|item| item.name.clone()).collect::<Vec<_>>(),
        };
        if self.is_defined("this", creator) {
            names.push("this".into());
        }

        let mut result = vec![];
        for name in names {
            if !self.types.variable(&name, &creator.environment)?.is_static() {
                result.push(name);
            }
        }

        Ok(result)
    }

    pub(super) fn share_variables(&mut self, frame: &Rc<Frame>, at: &At) -> Result<()> {
        let function = frame.environment.function.clone();
        for name in function.shared() {
            if function.refers(name) || self.types.variable(name, &frame.environment)?.is_static() {
                continue;
            }
            if let Some(parameter) = function.parameters.iter().find(|parameter| parameter.by_reference && parameter.name == name) {
                match self.place(name, frame) {
                    Some(place) if place.is_cell => continue,
                    _ => return unsupported(&parameter.at, "parameter by reference that a closure captures by reference"),
                }
            }
            let value = self.place(name, frame).map_or_else(|| NULL.into(), |place| self.load(&place));
            let place = self.declare(name, frame);
            let (state, slot) = (self.state(), tla::identifier(&place.slot));
            self.step(&format!("[{state} EXCEPT !.heap = Append(@, [value |-> {value}]), !.scopes[c].vars.{slot} = Object(Len({state}.heap) + 1)]"), at)?;
            frame.slots.borrow_mut().insert(name.into(), Place { is_cell: true, ..place });
        }

        Ok(())
    }

    pub(super) fn declare(&mut self, name: &str, frame: &Rc<Frame>) -> Place {
        if let Some(place) = self.place(name, frame) {
            return place;
        }
        let place = self.slot(frame, name);
        frame.slots.borrow_mut().insert(name.into(), place.clone());

        place
    }

    pub(super) fn closure(&mut self, function: &Rc<Function>, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let mut values = vec!["c".to_string()];
        let captures = self.captures(function, Some(frame))?;
        for name in &captures {
            values.push(self.captured(name, function, frame, at)?);
        }
        values.extend(self.defaults(function, &frame.environment.scope)?);
        let routine = self.routine(frame.environment.child(function), Some(frame), false, false, None)?;
        self.remember(function, captures, &routine, Some(frame));

        Ok(format!("{routine}({})", values.join(", ")))
    }

    pub(super) fn captured(&mut self, name: &str, function: &Function, frame: &Rc<Frame>, at: &At) -> Result<String> {
        if !function.refers(name) {
            return self.read(name, frame, at);
        }

        match self.place(name, frame).filter(|place| place.is_cell) {
            Some(place) => Ok(place.held(&self.state())),
            None => unsupported(at, "effect in a condition"),
        }
    }

    pub(super) fn method_closure(&mut self, kind: &Type, owner: String, at: &At) -> Result<String> {
        self.writable(at)?;
        let Some(environment) = kind.closure() else {
            return unsupported(at, "callable");
        };
        let binds_this = owner != WORKFLOW_OBJECT;
        let mut values = vec!["0".to_string()];
        values.extend(binds_this.then_some(owner));
        values.extend(self.defaults(&environment.function, &environment.scope)?);
        let routine = self.routine(environment.clone(), None, false, binds_this, None)?;
        self.remember(&environment.function, binds_this.then(|| "this".to_string()).into_iter().collect(), &routine, None);

        Ok(format!("{routine}({})", values.join(", ")))
    }

    fn remember(&mut self, function: &Rc<Function>, captures: Vec<String>, routine: &str, creator: Option<&Rc<Frame>>) {
        let entry = routine.trim_start_matches("New_").to_string();
        match self.literals.iter_mut().find(|literal| Rc::ptr_eq(&literal.function, function)) {
            Some(literal) => {
                literal.entries.push(entry);
                literal.creators.push(creator.cloned());
            }
            None => self.literals.push(Literal { function: function.clone(), captures, entries: vec![entry], creators: vec![creator.cloned()] }),
        }
    }

    pub(super) fn label(&self, environment: &Environment, at: &At) -> String {
        let mut environment = environment;
        while environment.function.shape != Shape::Method
            && let Some(parent) = &environment.parent
        {
            environment = parent;
        }
        let name = environment.function.name.as_str();

        format!("{}_{}", if name == CONSTRUCTOR { "construct".into() } else { tla::identifier(name) }, at.line)
    }

    fn is_defined(&self, name: &str, frame: &Rc<Frame>) -> bool {
        Self::binding(name, frame).is_some() || self.place(name, frame).is_some()
    }

    pub(super) fn clear_variables(&mut self, frame: &Frame, given: &[String], at: &At) -> Result<()> {
        let slots = frame.slots.borrow();
        let mut cleared: Vec<_> = slots.iter().filter(|(name, place)| !place.is_cell && !given.contains(name)).map(|(_, place)| place).collect();
        cleared.sort_by_key(|place| &place.slot);
        for place in cleared {
            self.store(place, NULL, at)?;
        }
        let block = self.writable(at)?;
        block.exit[1].1 = block.state.clone();

        Ok(())
    }
}

pub(super) fn variables(function: &Function) -> Vec<String> {
    fn add(names: &mut Vec<String>, name: &str) {
        if name != "this" && !names.iter().any(|other| other == name) {
            names.push(name.into());
        }
    }

    let mut names = vec![];
    for statement in &function.body {
        for expression in statement.expressions() {
            expression.walk(&mut |expression| match &expression.node {
                Node::Variable(name) => add(&mut names, name),
                Node::Closure(inner) if inner.shape == Shape::Arrow => variables(inner).iter().for_each(|name| add(&mut names, name)),
                Node::Closure(inner) => inner.uses.iter().for_each(|item| add(&mut names, &item.name)),
                _ => {}
            });
        }
    }
    names.retain(|name| function.parameters.iter().all(|parameter| parameter.name != *name));

    names
}
