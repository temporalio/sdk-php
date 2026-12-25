use super::call::{plain, values};
use super::error_handler;
use super::operands::given;
use super::{Bind, Made, Steps};
use crate::language::{Function, Loop, Parameter, Types};
use crate::late::{Called, Callee};
use twa_ir::graph::{Argument, Constant, Instruction, Operand, Reach};
use twa_ir::value::Atom;

const RUNS_CODE_LATER: [&str; 2] = ["spl_autoload_register", "register_tick_function"];
const BY_KEY: i64 = 2;
const BY_BOTH: i64 = 1;

impl Bind<'_> {
    pub(super) fn native(&self, function: Function, receiver: Option<Operand>, called: &Called, steps: &mut Steps<'_>) -> Operand {
        if let Some(called) = forwarded(function.name(), called, steps) {
            return self.call(&called, steps);
        }
        if let Some(result) = self.frame(function, &called.arguments, steps) {
            return result;
        }
        let Some(mut arguments) = arguments(function, &called.arguments) else {
            return steps.unknown("Call", format!("the arguments of {}", function.name()), values(called));
        };
        if RUNS_CODE_LATER.contains(&function.name()) {
            let reached = self.values_here(steps).into_iter().chain(arguments).collect();

            return steps.unknown("Call", format!("the time of the calls of the function that {} takes", function.name()), Reach::Values(reached));
        }
        while arguments.last().is_some_and(|last| Types::of(&steps.content(last)).is_only(Types::ABSENT)) {
            arguments.pop();
        }
        if let Some(result) = self.each_pattern(function.name(), &arguments, steps) {
            return result;
        }
        let arguments = self.callbacks(function, arguments, steps);
        if let Some(old) = error_handler::changed(function.name(), &arguments, steps) {
            return old;
        }
        if let Some((turn, operands)) = turn(function.name(), &arguments, steps).filter(|_| self.is_there(function)) {
            let turn = Operand::Function(self.add(Made::Loop(turn)));

            return steps.emit(Instruction::Call(turn, operands.into_iter().map(Argument::Value).collect()));
        }
        if let Some(receiver) = &receiver
            && self.fill_error(function, receiver, &arguments, steps)
        {
            return Operand::NULL;
        }
        self.name_hidden_calls(function, receiver.as_ref(), &arguments, steps);
        let first = usize::from(receiver.is_some());
        let operands: Vec<_> = receiver.into_iter().chain(arguments).collect();
        if let Some(reason) = function.not_known() {
            steps.unknown("Call", format!("{}(): {reason}", self.title(function)), Reach::Nothing);
        }
        let result = steps.compute(function.row(), operands.clone());
        for (position, row) in function.written() {
            let is_rest = function.parameters()[position].is_variadic;
            let own = |(index, _): &&(usize, _)| *index == position || is_rest && *index > position;
            for (_, place) in called.places.iter().filter(own).filter(|(index, _)| operands.len() > first + index) {
                let value = steps.compute(row.clone(), operands.clone());
                self.write(place, &value, false, steps);
            }
        }

        result
    }

    pub(super) fn title(&self, function: Function) -> String {
        let declared = || {
            let (class, method) = function.name().split_once("::")?;
            let class = self.index.class(class).ok()?;
            let method = class.method(method).ok()??;

            Some(format!("{}::{}", class.name(), method.name))
        };

        declared().unwrap_or_else(|| function.name().into())
    }

    fn callbacks(&self, function: Function, arguments: Vec<Operand>, steps: &mut Steps<'_>) -> Vec<Operand> {
        let count = arguments.len();
        let mut callback = |(position, argument): (usize, Operand)| {
            let callable = if function.is_callback(position, count) { self.known_callable(&argument, steps) } else { None };

            callable.unwrap_or(argument)
        };

        arguments.into_iter().enumerate().map(&mut callback).collect()
    }
}

fn forwarded(name: &str, called: &Called, steps: &Steps<'_>) -> Option<Called> {
    let is_array = |list: &Operand| Types::of(&steps.content(list)).is_only(Types::ARRAY);
    let (callback, arguments, fixed) = match (name, &called.arguments[..]) {
        ("call_user_func", [Argument::Value(callback), rest @ ..]) => (callback, rest.to_vec(), (0..rest.len()).collect()),
        ("call_user_func_array", [Argument::Value(callback), Argument::Value(list)]) if is_array(list) => {
            (callback, vec![Argument::Spread(list.clone())], vec![])
        }
        _ => return None,
    };
    let is_weak = matches!(&called.callee, Callee::Function(names) if names.len() > 1);

    Some(Called { callee: Callee::Value(callback.clone()), arguments, places: vec![], fixed, is_weak })
}

fn arguments(function: Function, arguments: &[Argument]) -> Option<Vec<Operand>> {
    if let Some(plain) = plain(arguments) {
        return Some(plain);
    }
    let own = |(position, parameter): (usize, &Parameter)| given(arguments, position, parameter.name);
    let operands: Vec<_> = function.parameters().iter().enumerate().map(own).collect::<Option<_>>()?;

    (operands.iter().flatten().count() == arguments.len()).then(|| operands.into_iter().map(|operand| operand.cloned().unwrap_or(Operand::ABSENT)).collect())
}

fn turn(name: &str, arguments: &[Operand], steps: &Steps<'_>) -> Option<(Loop, Vec<Operand>)> {
    let is_known = |callback: &Operand| steps.content(callback).is_known_callable();
    match (name, arguments) {
        ("array_map", [callback, _]) if is_known(callback) => Some((Loop::Map, arguments.to_vec())),
        ("array_filter", [array]) => Some((Loop::FilterByTruth, vec![array.clone(), Operand::NULL])),
        ("array_filter", [_, callback]) if is_known(callback) => Some((Loop::FilterByItem, arguments.to_vec())),
        ("array_filter", [array, callback, mode]) if is_known(callback) => {
            let turn = match steps.content(mode).single() {
                Some(Atom::Constant(Constant::Int(BY_KEY))) => Loop::FilterByKey,
                Some(Atom::Constant(Constant::Int(BY_BOTH))) => Loop::FilterByBoth,
                _ => return None,
            };

            Some((turn, vec![array.clone(), callback.clone()]))
        }
        ("array_reduce", [array, callback]) if is_known(callback) => Some((Loop::Reduce, vec![array.clone(), callback.clone(), Operand::NULL])),
        ("array_reduce", [_, callback, _]) if is_known(callback) => Some((Loop::Reduce, arguments.to_vec())),
        _ => None,
    }
}
