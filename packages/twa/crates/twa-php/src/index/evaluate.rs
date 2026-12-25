use super::Index;
use super::definition::Definition;
use super::fold::{fold, key};
use super::missing::{Gap, Missing};
use super::php;
use super::scope::Scope;
use super::value::Value;
use crate::declaration::Type;
use crate::language::Operator;
use crate::late::{Callee, ClassReference, Instruction, Late, Passed, Place, Routine, Step};
use indexmap::IndexMap;
use twa_ir::graph::{Argument, Base, Constant, Creation, End, Float, FunctionId, Key, Link, Name, Operand, Row};

const LONGEST_CHAIN: usize = 100;

struct Evaluation<'i> {
    index: &'i Index,
    scope: &'i Scope,
    registers: Vec<Option<Value>>,
}

impl Index {
    pub fn value(&self, routine: FunctionId, scope: &Scope) -> Value {
        let function = self.routine(routine);
        let evaluation = Evaluation { index: self, scope, registers: vec![None; function.routine.registers] };

        evaluation.run(&function.routine)
    }

    pub(super) fn value_before(&self, definition: &Definition, scope: &Scope) -> Value {
        let function = self.routine(definition.function);
        let mut evaluation = Evaluation { index: self, scope, registers: vec![None; function.routine.registers] };
        for step in &function.routine.blocks[definition.block].steps[..definition.step] {
            evaluation.run_step(step);
        }

        evaluation.operand(&definition.value)
    }

    pub fn typed_value(&self, routine: FunctionId, hint: Option<&Type>, scope: &Scope) -> Value {
        match self.value(routine, scope) {
            Value::Constant(Constant::Int(value)) if hint.is_some_and(takes_only_float) => Value::Constant(Constant::Float(Float(value as f64))),
            value => value,
        }
    }

    pub fn constant(&self, class: &str, name: &str) -> Value {
        let class = match self.class(class) {
            Ok(class) => class,
            Err(missing) => return Value::Missing(missing),
        };
        let Some(constant) = class.constants.get(name) else {
            let missing = class.gaps.iter().find_map(|gap| if let Gap::Class { missing, .. } = gap { Some(missing.clone()) } else { None });

            return Value::Missing(missing.unwrap_or_else(|| Missing::Absent(format!("{}::{name}", class.name()).into())));
        };
        if constant.is_case {
            return Value::Case { class: constant.scope.class.clone(), name: constant.name.clone() };
        }
        let place = (constant.scope.class.clone(), constant.name.clone());
        let full_name = format!("{}::{name}", place.0);
        if php::is_of_machine(&full_name) {
            return Value::GlobalConstant(vec![full_name.into()]);
        }
        let is_endless = self.evaluating.borrow().len() == LONGEST_CHAIN || self.evaluating.borrow().contains(&place);
        if is_endless {
            return Value::Missing(Missing::Endless(format!("{}::{name}", place.0).into()));
        }
        self.evaluating.borrow_mut().push(place);
        let value =
            constant.value.map_or(Value::unknown("a constant without a value"), |value| self.typed_value(value, constant.hint.as_ref(), &constant.scope));
        self.evaluating.borrow_mut().pop();

        value
    }

    pub fn case_field(&self, class: &str, name: &Name, field: &[u8]) -> Value {
        match field {
            b"name" => Value::text(name),
            b"value" => {
                let class = self.class(class).ok();
                let case = class.as_ref().and_then(|class| class.constants.get(name));
                let value = case.and_then(|case| case.value.map(|value| self.value(value, &case.scope)));

                value.unwrap_or_else(|| Value::unknown("the value of a case without a value"))
            }
            _ => Value::unknown("a property of an object"),
        }
    }
}

fn takes_only_float(hint: &Type) -> bool {
    match hint {
        Type::Float => true,
        Type::Nullable(inner) => takes_only_float(inner),
        Type::Union(members) => members.contains(&Type::Float) && !members.contains(&Type::Int),
        _ => false,
    }
}

impl Evaluation<'_> {
    fn run(mut self, routine: &Routine) -> Value {
        let mut block = &routine.blocks[0];
        loop {
            block.steps.iter().for_each(|step| self.run_step(step));
            let next = match &block.end {
                End::Jump(next) => *next,
                End::Return(value) => return self.operand(value),
                End::Branch { condition, then, otherwise } => match self.operand(condition).truth() {
                    Some(truth) => {
                        if truth {
                            *then
                        } else {
                            *otherwise
                        }
                    }
                    None => return self.operand(condition).obstacle().unwrap_or_else(|| Value::unknown("a condition")),
                },
                End::Suspend { .. } | End::Throw(_) | End::Exit(_) => return Value::unknown("a jump out of a constant expression"),
            };
            block = &routine.blocks[next];
        }
    }

    fn run_step(&mut self, step: &Step) {
        let value = self.step(&step.instruction);
        if let (Some(into), Some(value)) = (step.into, value) {
            self.registers[into] = Some(value);
        }
    }

    fn operand(&self, operand: &Operand) -> Value {
        match operand {
            Operand::Constant(constant) => Value::Constant(constant.clone()),
            Operand::Register(register) => self.registers[*register].clone().unwrap_or_else(|| Value::unknown("a result without a value")),
            Operand::Slot(_) => Value::unknown("a variable"),
            Operand::Function(function) => Value::Closure(*function),
        }
    }

    fn step(&mut self, instruction: &Instruction) -> Option<Value> {
        Some(match instruction {
            Instruction::Compute(row, operands) => self.compute(row, operands),
            Instruction::Store(place, value) => return self.store(place, self.operand(value)),
            Instruction::Load(place, _) => self.load(place),
            Instruction::New(Creation::Closure { function, .. }) => Value::Closure(*function),
            Instruction::Call(target, arguments) => self.call(target, arguments),
            Instruction::Late(late) => self.late(late),
            Instruction::Unknown { reason, .. } => Value::Unknown(reason.clone()),
            Instruction::Refer(_) | Instruction::Bind(..) | Instruction::Unset(_) | Instruction::New(_) => Value::unknown("not a constant expression"),
        })
    }

    fn compute(&self, row: &Row, operands: &[Operand]) -> Value {
        let operands: Vec<_> = operands.iter().map(|operand| self.operand(operand)).collect();
        match (Operator::of(row), &operands[..]) {
            (Some(Operator::Array), []) => Value::Array(IndexMap::new()),
            (Some(Operator::Spread), [Value::Array(first), Value::Array(second)]) => spread(first, second),
            (Some(operator), operands) => fold(operator, operands)
                .or_else(|| operands.iter().find_map(Value::obstacle))
                .unwrap_or_else(|| Value::unknown(format!("the operator {}", row.name))),
            (None, _) => Value::unknown(format!("the operator {}", row.name)),
        }
    }

    fn store(&mut self, place: &Place, value: Value) -> Option<Value> {
        let link = match &place.links[..] {
            [Link::Append] => None,
            [Link::Index(index)] => Some(self.operand(index)),
            _ => return Some(Value::unknown("a write in a constant expression")),
        };
        let Base::Value(Operand::Register(register)) = &place.base else { return Some(Value::unknown("a write in a constant expression")) };
        let array = self.registers[*register].take();
        self.registers[*register] = Some(match array {
            Some(Value::Array(mut items)) => match link.as_ref().map_or_else(|| next(&items), key) {
                Some(key) => {
                    items.insert(key, value);

                    Value::Array(items)
                }
                None => link.and_then(|link| link.obstacle()).unwrap_or_else(|| Value::unknown("a key of an array")),
            },
            other => other.unwrap_or_else(|| Value::unknown("a write in a constant expression")),
        });

        None
    }

    fn load(&self, place: &Place) -> Value {
        let Base::Value(base) = &place.base else { return Value::unknown("a variable") };
        place.links.iter().fold(self.operand(base), |value, link| match (value, link) {
            (value @ (Value::Missing(_) | Value::Unknown(_)), _) => value,
            (Value::Array(items), Link::Index(index)) => {
                let found = key(&self.operand(index)).and_then(|key| items.get(&key).cloned());

                found.unwrap_or_else(|| Value::unknown("an element that the array does not have"))
            }
            (Value::Case { class, name }, Link::Field(field)) => match self.operand(field) {
                Value::Constant(Constant::Text(field)) => self.index.case_field(&class, &name, &field),
                _ => Value::unknown("a property of an object"),
            },
            _ => Value::unknown("a part of a value"),
        })
    }

    fn late(&self, late: &Late) -> Value {
        match late {
            Late::Constant(names) => match names.iter().find_map(|name| php::constant(name)) {
                Some(constant) => Value::Constant(constant),
                None => match &names.iter().map(|name| self.index.global_constant(name)).find(|values| !values.is_empty()).unwrap_or_default()[..] {
                    [value] => value.clone(),
                    _ => Value::GlobalConstant(names.clone()),
                },
            },
            Late::ClassConstant { class, name } => match (self.class(class), self.operand(name)) {
                (Some(class), Value::Constant(Constant::Text(name))) if name.eq_ignore_ascii_case(b"class") => Value::text(&class),
                (Some(class), Value::Constant(Constant::Text(name))) => self.index.constant(&class, &String::from_utf8_lossy(&name)),
                _ => Value::unknown("a constant of an unknown class"),
            },
            Late::Prepare(Callee::New(class)) => match self.class(class) {
                Some(class) => Value::Object { class, arguments: vec![] },
                None => Value::unknown("an object of an unknown class"),
            },
            Late::Pass { passed: Passed::Value(value) | Passed::Result(value) | Passed::Temporary(value) | Passed::Spread(value), .. } => self.operand(value),
            _ => Value::unknown("not a constant expression"),
        }
    }

    fn class(&self, reference: &ClassReference) -> Option<Name> {
        self.scope.reference(reference, &self.scope.class)
    }

    fn call(&self, target: &Operand, arguments: &[Argument]) -> Value {
        let Value::Object { class, .. } = self.operand(target) else { return Value::unknown("a call") };
        let mut passed = vec![];
        for argument in arguments {
            match (argument, self.operand(argument.operand())) {
                (Argument::Value(_), value) => passed.push((None, value)),
                (Argument::Named(name, _), value) => passed.push((Some(name.clone()), value)),
                (Argument::Spread(_), Value::Array(items)) => passed.extend(items.into_iter().map(|(key, value)| match key {
                    Key::Text(name) => (Some(String::from_utf8_lossy(&name).into()), value),
                    Key::Int(_) | Key::Content => (None, value),
                })),
                (Argument::Spread(_), _) => return Value::unknown("a spread of an unknown value"),
            }
        }

        Value::Object { class, arguments: passed }
    }
}

fn next(items: &IndexMap<Key, Value>) -> Option<Key> {
    let last = items.keys().filter_map(|key| if let Key::Int(number) = key { Some(*number) } else { None }).max();

    last.map_or(Some(0), |last| last.checked_add(1)).map(Key::Int)
}

fn spread(first: &IndexMap<Key, Value>, second: &IndexMap<Key, Value>) -> Value {
    let mut items = first.clone();
    for (key, value) in second {
        let key = if let Key::Int(_) = key { next(&items) } else { Some(key.clone()) };
        let Some(key) = key else { return Value::unknown("an item after the greatest key of an array") };
        items.insert(key, value.clone());
    }

    Value::Array(items)
}
