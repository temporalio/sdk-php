use super::given::Given;
use super::inputs::{Inputs, of_target};
use super::language::Language;
use super::machine::Machine;
use super::table::Fact;
use crate::effect::Effect;
use crate::engine::{ContextId, Flow};
use crate::graph::{Argument, Constant, FunctionId, Parameter, Passing};
use crate::value::{Atom, Content, Kinds, Shape, Value};

impl<L: Language> Machine<'_, '_, L> {
    pub(super) fn call(&mut self, target: &Value, arguments: &[Argument]) -> Option<Value> {
        let mut given = vec![];
        for argument in arguments {
            let value = self.read(argument.operand());
            given.push(match argument {
                Argument::Value(_) => Given::Value(value),
                Argument::Named(name, _) => Given::Named(name.clone(), value),
                Argument::Spread(_) => Given::Spread(value),
            });
        }
        let (callables, others) = target.content.split(|atom| atom.is_callable() && !matches!(atom, Atom::Coroutine(_)));
        let mut result: Option<Value> = None;
        for atom in callables.atoms() {
            let (value, contexts) = self.call_one(atom, &given);
            self.values.record.calls.entry((self.context, self.site)).or_default().extend(contexts);
            if let Some(value) = value {
                self.add_result(&mut result, &value);
            }
        }
        if others.is_open() || others.has_objects() {
            let given = given.into_iter().map(|given| match given {
                Given::Value(value) | Given::Named(_, value) | Given::Spread(value) => value,
            });
            let given = given.chain([target.clone()]).collect();
            if let Some(value) = self.apply(&Effect::unknown(Content::any()), given) {
                self.add_result(&mut result, &value);
            }
        } else if !others.is_nothing() {
            self.raise_unknown(Content::any_of(Kinds::OBJECT));
        }

        result.map(|value| self.settle(value))
    }

    pub(super) fn add_result(&mut self, result: &mut Option<Value>, value: &Value) {
        let mut joined = result.take().unwrap_or_default();
        self.join(&mut joined, &value.clone().unnamed());
        *result = Some(joined);
    }

    fn call_one(&mut self, target: &Atom, given: &[Given]) -> (Option<Value>, Vec<ContextId>) {
        let (Atom::Function(function) | Atom::Closure(_, function) | Atom::Method(_, function)) = target else { return (None, vec![]) };
        let flow = self.values.flow_of(*function);
        let inputs = of_target(&flow, target, &self.values.heap, self.work);

        self.call_with(&flow, inputs, given)
    }

    pub(super) fn call_with(&mut self, flow: &Flow<L::Late>, inputs: Inputs, given: &[Given]) -> (Option<Value>, Vec<ContextId>) {
        let Some(arguments) = self.bind(flow, given) else { return (None, vec![]) };
        let contexts = self.values.enter(flow, Inputs { arguments, ..inputs }, self.values.apart(flow.function), self.work);
        let mut result = None;
        for context in &contexts {
            if flow.routine.is_coroutine {
                self.new_coroutine(*context, &mut result);
            } else {
                self.finish_call(*context, &mut result);
            }
        }

        (result, contexts)
    }

    fn new_coroutine(&mut self, context: ContextId, result: &mut Option<Value>) {
        if self.values.heap.coroutines.entry(self.site).or_default().insert(context) {
            self.work.wake(&Fact::Coroutine(self.site));
        }
        self.add_result(result, &Value::new(Content::atom(Atom::Coroutine(self.site))));
    }

    pub(super) fn finish_call(&mut self, id: ContextId, result: &mut Option<Value>) {
        self.work.read(Fact::Returned(id));
        self.work.read(Fact::Raised(id));
        self.work.read(Fact::Written(id));
        let context = self.values.contexts.get(id);
        let (returned, raised, writes) = (context.returned.clone(), context.raised.clone(), context.writes.clone());
        self.write(&writes);
        if let Some(raised) = raised {
            self.raise(&raised);
        }
        if let Some(returned) = returned {
            self.add_result(result, &returned);
        }
    }

    fn bind(&mut self, flow: &Flow<L::Late>, given: &[Given]) -> Option<Vec<Value>> {
        self.check_given(flow, given);
        for given in given {
            if let Given::Spread(value) = given {
                self.run_accessor(value);
            }
        }
        let mut bound = vec![];
        for (position, parameter) in flow.routine.parameters.iter().enumerate() {
            let value = if parameter.is_variadic { self.rest(position, parameter.passing, given) } else { self.one(flow, position, parameter, given) };
            let mut value = if parameter.passing == Passing::Value { self.dereference(value) } else { value };
            if value.content.has(&Constant::Absent) {
                value = self.with_default(value, parameter.default)?;
            }
            bound.push(match parameter.passing {
                Passing::Value if !parameter.is_variadic => self.accepted(flow.function, position, value)?,
                Passing::Cell if !parameter.is_variadic => self.lent_cell(value),
                _ => value,
            });
        }

        Some(bound)
    }

    fn accepted(&mut self, function: FunctionId, position: usize, value: Value) -> Option<Value> {
        let wanted = self.values.language.parameter(function, position);
        let fit = value.content.fit(&wanted, self.values.language);
        if fit.can_fail {
            self.raise_unknown(Content::any_of(Kinds::OBJECT));
        }

        (!fit.content.is_nothing()).then_some(Value { content: fit.content, ..value })
    }

    fn one(&mut self, flow: &Flow<L::Late>, position: usize, parameter: &Parameter, given: &[Given]) -> Value {
        let is_own = |own: &crate::graph::Name| *own == flow.routine.slots[parameter.slot];
        let spread = given.iter().position(|given| matches!(given, Given::Spread(_))).unwrap_or(usize::MAX);
        for (index, given) in given.iter().take(spread).enumerate() {
            match given {
                Given::Named(name, value) if is_own(name) => return value.clone(),
                Given::Value(value) if index == position => return value.clone(),
                Given::Value(_) | Given::Named(..) | Given::Spread(_) => {}
            }
        }
        let mut value = Value::constant(Constant::Absent);
        for given in given.iter().skip(spread).filter(|_| spread <= position) {
            let possible = match given {
                Given::Spread(value) => self.raw_index(value, None),
                Given::Value(value) | Given::Named(_, value) => value.clone(),
            };
            self.join(&mut value, &possible.unnamed());
        }
        for given in given.iter().skip(spread) {
            if let Given::Named(name, named) = given
                && is_own(name)
            {
                self.join(&mut value, &named.clone().unnamed());
            }
        }

        self.settle(value)
    }

    fn rest(&mut self, position: usize, passing: Passing, given: &[Given]) -> Value {
        let mut given = given.to_vec();
        if passing == Passing::Cell {
            for given in &mut given {
                if let Given::Value(value) | Given::Named(_, value) = given {
                    *value = self.lent_cell(value.clone());
                }
            }
        }
        let mut shape = Shape::default();
        let mut has_spread = false;
        for (index, given) in given.iter().enumerate() {
            match given {
                Given::Value(value) if index >= position => shape.push(value.clone(), &mut self.values.lost),
                Given::Value(value) if has_spread => shape.set(None, value.clone(), &mut self.values.lost),
                Given::Named(_, value) => shape.set(None, value.clone(), &mut self.values.lost),
                Given::Spread(value) => {
                    let item = self.raw_index(value, None);
                    shape.set(None, item, &mut self.values.lost);
                    has_spread = true;
                }
                Given::Value(_) => {}
            }
        }

        self.settle(Value::new(Content::shape(shape)))
    }

    fn with_default(&mut self, value: Value, default: Option<FunctionId>) -> Option<Value> {
        let returned = match default {
            Some(default) => {
                let (returned, contexts) = self.call_one(&Atom::Function(default), &[]);
                self.values.record.defaults.entry((self.context, self.site)).or_default().extend(contexts);

                returned
            }
            None => {
                self.raise_unknown(Content::any_of(Kinds::OBJECT));

                None
            }
        };
        let mut content = value.unnamed();
        content.content = content.content.without(&Constant::Absent);
        let mut result = (!content.content.is_nothing()).then_some(content);
        if let Some(returned) = returned {
            self.add_result(&mut result, &returned);
        }

        result.map(|value| self.settle(value))
    }
}
