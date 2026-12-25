use crate::engine::frame::{Bound, Frame, Held};
use crate::engine::object::Target;
use crate::engine::{Engine, Outcome};
use crate::value::{Array, Value, cell};
use std::rc::Rc;
use twa_ir::graph::{Argument, Constant, Instruction as Known, Link, Operand, Place, Row};
use twa_ir::values::CONSTANT;
use twa_php::declaration::Type;
use twa_php::language::{Function, Operator, function_of};
use twa_php::late::{ClassReference, Instruction, Step};

impl Engine<'_> {
    pub fn compute_known(&mut self, frame: &mut Frame, row: &Rc<Row>, operands: &[Operand]) -> Outcome<Held> {
        if let Some((function, written)) = function_of(row) {
            return self.function_row(frame, function, written, operands);
        }
        if &*row.name == CONSTANT {
            return self.held(frame, &operands[0]);
        }
        match Operator::of(row) {
            Some(Operator::Copy | Operator::Offset) => self.held(frame, &operands[0]),
            Some(Operator::Array) if !operands.is_empty() => {
                let pairs = (0..).zip(operands).map(|(position, value)| (Some(Operand::int(position)), value.clone())).collect();

                self.array_with(frame, Value::from(Array::default()), pairs)
            }
            Some(Operator::Map) => {
                let pairs = operands.chunks(2).map(|pair| (Some(pair[0].clone()), pair[1].clone())).collect();

                self.array_with(frame, Value::from(Array::default()), pairs)
            }
            Some(Operator::WithElement) => {
                let source = self.operand(frame, &operands[0])?;

                self.array_with(frame, source, vec![(Some(operands[1].clone()), operands[2].clone())])
            }
            Some(Operator::WithLast) => {
                let source = self.operand(frame, &operands[0])?;

                self.array_with(frame, source, vec![(None, operands[1].clone())])
            }
            Some(Operator::InstanceOf) => {
                let class = |operand: &Operand| match operand {
                    Operand::Constant(Constant::Text(text)) => ClassReference::Named(String::from_utf8_lossy(text).into()),
                    operand => ClassReference::Value(operand.clone()),
                };
                let classes: Vec<_> = operands[1..].iter().map(class).collect();

                self.instance_of(frame, &operands[0], &classes)
            }
            Some(Operator::Throwable) => self.new_error(frame, operands),
            Some(Operator::Typed | Operator::Converted) => {
                let value = self.operand(frame, &operands[0])?;
                let (hint, is_strict) = (self.operand(frame, &operands[1])?, self.operand(frame, &operands[2])?);
                let hint = Type::of(&self.name_of(&hint)?).ok_or_else(|| self.unknown("Compute", "a type"))?;
                if matches!(value, Value::Float(_) | Value::Text(_)) {
                    return Ok(Held::Value(value));
                }
                let fitted = self.fit(value.clone(), &hint, None, None, matches!(is_strict, Value::Bool(true)))?;

                Ok(Held::Value(fitted.unwrap_or(value)))
            }
            Some(Operator::Items) => {
                let value = self.operand(frame, &operands[0])?;
                if let Value::Array(_) = value {
                    return Ok(Held::Value(value));
                }

                self.properties_of(&value).map(|items| Held::Value(items.into()))
            }
            Some(operator @ (Operator::Count | Operator::ItemAt | Operator::KeyAt)) => self.part(frame, operator, operands).map(Held::Value),
            Some(Operator::Spread) => self.compute(frame, Operator::Spread, &operands[..2]),
            Some(operator) => self.compute(frame, operator, operands),
            None => Err(self.unknown("Compute", &*row.name)),
        }
    }

    pub fn new_error(&mut self, frame: &Frame, operands: &[Operand]) -> Outcome<Held> {
        let mut values = vec![];
        for operand in operands {
            values.push(self.operand(frame, operand)?);
        }
        let class = self.name_of(&values[0])?;
        let class = self.required_class(&class)?;
        let object = self.instantiate(&class)?;
        let given = vec![values[1].clone(), values.get(3).cloned().unwrap_or(Value::Int(0)), values[2].clone()];
        self.call_method(&object, "__construct", given)?;

        Ok(Held::Value(Value::Object(object)))
    }

    fn part(&mut self, frame: &Frame, operator: Operator, operands: &[Operand]) -> Outcome<Value> {
        let source = self.operand(frame, &operands[0])?;
        let Value::Array(array) = &source else { return Err(self.unknown("Compute", "a part of a value that is no array")) };
        let position = operands.get(1).map(|position| self.operand(frame, position)).transpose()?;
        let item = match position {
            Some(Value::Int(position)) => usize::try_from(position - 1).ok().and_then(|position| array.items.get_index(position)),
            _ => None,
        };

        Ok(match operator {
            Operator::Count => Value::Int(array.items.len() as i64),
            Operator::KeyAt => item.map_or(Value::Null, |(key, _)| key.value()),
            _ => item.map_or(Value::Null, |(_, slot)| slot.value()),
        })
    }

    fn array_with(&mut self, frame: &mut Frame, source: Value, pairs: Vec<(Option<Operand>, Operand)>) -> Outcome<Held> {
        let register = frame.registers.len();
        frame.registers.push(Held::Value(source));
        for (key, value) in pairs {
            let link = key.map_or(Link::Append, Link::Index);
            let instruction: Instruction = Known::Store(Place::value(Operand::Register(register)).with(link), value);
            self.run_step(frame, &Step { into: None, instruction, line: frame.activation.line.get() })?;
        }
        let result = std::mem::take(&mut frame.registers[register]);
        frame.registers.truncate(register);

        Ok(result)
    }

    pub fn function_row(&mut self, frame: &mut Frame, function: Function, written: Option<usize>, operands: &[Operand]) -> Outcome<Held> {
        if let Some(position) = written {
            let value = self.bound.written.get(position).map(|cell| cell.borrow().clone());

            return Ok(Held::Value(value.unwrap_or(Value::Null)));
        }
        let mut values = vec![];
        for operand in operands {
            values.push(self.operand(frame, operand)?);
        }
        if let (Some(answer), [_]) = (has_type(function.name(), &values), &values[..]) {
            return Ok(Held::Value(Value::Bool(answer)));
        }
        if let Some((class, method)) = function.name().split_once("::") {
            return self.method_row(frame, class, method, function.has_receiver(), values);
        }
        let cells: Vec<_> = values.into_iter().map(cell).collect();
        let is_written = |position: usize| function.parameters().get(position).or(function.parameters().last()).is_some_and(|own| own.is_written);
        let first = frame.registers.len();
        for (position, cell) in cells.iter().enumerate() {
            frame.registers.push(if is_written(position) { Held::Cell(cell.clone()) } else { Held::Value(cell.borrow().clone()) });
        }
        let arguments: Vec<_> = (0..cells.len()).map(|position| Argument::Value(Operand::Register(first + position))).collect();
        let result = self.call_bound(
            frame,
            Bound {
                is_direct: self.bound.is_compiled_call && function.name().starts_with("call_user_func"),
                ..Bound::plain(Target::Library(function.name().into()))
            },
            &arguments,
        )?;
        frame.registers.truncate(first);
        self.bound.written = cells;

        Ok(result)
    }

    fn method_row(&mut self, frame: &Frame, class: &str, method: &str, has_receiver: bool, mut values: Vec<Value>) -> Outcome<Held> {
        if !has_receiver {
            let class = self.required_class(class)?;
            let bound = self.static_method(&class, method, false)?;

            return self.invoke(bound, values.into());
        }
        match values.remove(0) {
            Value::Object(object) if frame.activation.is_hidden && object.generator().is_some() => {
                if method == "rewind" && object.generator().is_some_and(|generator| generator.is_done()) {
                    return Err(self.throw("Exception", "Cannot traverse an already closed generator"));
                }

                self.call_iterator(&object, method)
            }
            Value::Object(object) if object.closure().is_some() || object.class.method(&method.to_ascii_lowercase()).is_some() => {
                self.call_method(&object, &method.to_ascii_lowercase(), values).map(Held::Value)
            }
            _ => Err(self.unknown("Call", format!("the method {class}::{method}"))),
        }
    }
}

fn has_type(function: &str, values: &[Value]) -> Option<bool> {
    let value = values.first()?;

    Some(match function {
        "is_array" => matches!(value, Value::Array(_)),
        "is_object" => matches!(value, Value::Object(_)),
        "is_string" => matches!(value, Value::Text(_)),
        "is_int" => matches!(value, Value::Int(_)),
        _ => return None,
    })
}
