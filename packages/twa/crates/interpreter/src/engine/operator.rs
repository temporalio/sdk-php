use super::convert::{has_exact_integer, integer_of};
use super::frame::{Frame, Held};
use super::object::{Field, Inner, Instance, title};
use super::{Engine, Outcome};
use crate::number::numeric;
use crate::value::{Array, Key, Object, Slot, Value};
use std::rc::Rc;
use twa_ir::graph::Operand;
use twa_php::language::Operator;

fn refusal(engine: &mut Engine, left: &Value, right: &Value, operator: Operator) -> crate::host::Stop {
    engine.type_error(format!("Unsupported operand types: {} {} {}", left.type_name(), operator.name(), right.type_name()))
}

impl Engine<'_> {
    pub fn compute(&mut self, frame: &mut Frame, operator: Operator, operands: &[Operand]) -> Outcome<Held> {
        let mut values = vec![];
        for operand in operands {
            values.push(self.operand(frame, operand)?);
        }
        if let Some(Value::Unknown(unknown)) = values.iter().find(|value| matches!(value, Value::Unknown(_))) {
            return match operator {
                Operator::Echo | Operator::ToBool | Operator::Unmatched | Operator::NoObject | Operator::Chain | Operator::Clone => {
                    Err(self.unknown_value(unknown))
                }
                _ => Ok(Held::Value(Value::Unknown(unknown.clone()))),
            };
        }
        if let [left, right] = values.as_slice() {
            return self.binary(operator, left, right).map(Held::Value);
        }
        let value = values.first().cloned().unwrap_or(Value::Null);

        self.unary(frame, operator, value).map(Held::Value)
    }

    fn unary(&mut self, frame: &mut Frame, operator: Operator, value: Value) -> Outcome<Value> {
        Ok(match operator {
            Operator::Echo => {
                let text = self.text_of(&value)?;
                self.write(&text)?;

                Value::Null
            }
            Operator::Copy => value,
            Operator::Not => Value::Bool(!self.truth(&value)?),
            Operator::ToBool => Value::Bool(self.truth(&value)?),
            Operator::ToInt => Value::Int(self.integer(&value)?),
            Operator::ToFloat => Value::Float(self.float(&value)?),
            Operator::ToText => Value::Text(self.text_of(&value)?),
            Operator::ToArray => self.cast_to_array(&value)?,
            Operator::ToObject => self.cast_to_object(&value)?,
            Operator::ToNull => Value::Null,
            Operator::IsNull => Value::Bool(value.is_null()),
            Operator::Array => Array::default().into(),
            Operator::Plus => self.binary(Operator::Multiply, &value, &Value::Int(1))?,
            Operator::Negate => self.binary(Operator::Multiply, &value, &Value::Int(-1))?,
            Operator::Complement => self.complement(&value)?,
            Operator::Increment => self.increment(value)?,
            Operator::Decrement => self.decrement(value)?,
            Operator::Clone => self.clone_object(&value)?,
            Operator::Unmatched => return Err(self.unmatched(&value)),
            Operator::Silence => {
                let level = self.silence();
                frame.silenced.push(level);

                Value::Int(level)
            }
            Operator::Restore => {
                frame.silenced.pop();
                if let Value::Int(level) = value {
                    self.restore(level);
                }

                Value::Null
            }
            _ => return Err(self.unknown("Compute", operator.name())),
        })
    }

    fn unmatched(&mut self, value: &Value) -> crate::host::Stop {
        let text = match value {
            Value::Object(object) if self.case_name(object).is_none() => format!("of type {}", value.type_name()),
            Value::Array(_) => "of type array".into(),
            Value::Float(number) if number.fract() == 0.0 => return self.unknown("Match", "the text of a number"),
            value => String::from_utf8_lossy(&self.short_text(value)).into_owned(),
        };

        self.throw("UnhandledMatchError", format!("Unhandled match case {text}"))
    }

    pub fn binary(&mut self, operator: Operator, left: &Value, right: &Value) -> Outcome<Value> {
        Ok(match operator {
            Operator::Identical => Value::Bool(self.is_identical(left, right)?),
            Operator::NotIdentical => Value::Bool(!self.is_identical(left, right)?),
            Operator::Equal => Value::Bool(self.is_equal(left, right)?),
            Operator::NotEqual => Value::Bool(!self.is_equal(left, right)?),
            Operator::Less => Value::Bool(self.compare_values(left, right)? < 0),
            Operator::LessOrEqual => Value::Bool(self.compare_values(left, right)? <= 0),
            Operator::Compare => Value::Int(self.compare_values(left, right)?),
            Operator::LogicalXor => Value::Bool(self.truth(left)? != self.truth(right)?),
            Operator::NoObject => {
                let (kind, name) = (left.value_name(), self.text_of(right)?);
                let name = String::from_utf8_lossy(&name);

                return Err(self.error(format!("Call to a member function {name}() on {kind}")));
            }
            Operator::Concat => {
                let (left, right) = (self.text_of(left)?, self.text_of(right)?);

                Value::Text([&left[..], &right[..]].concat().into())
            }
            Operator::Spread => self.spread(left, right)?,
            Operator::Chain => {
                self.chain(left, right);

                Value::Null
            }
            Operator::Add => match (left, right) {
                (Value::Array(left), Value::Array(right)) => {
                    let mut result = Array::clone(left);
                    for (key, slot) in &right.items {
                        if !result.items.contains_key(key) {
                            result.insert(key.clone(), slot.clone());
                        }
                    }

                    result.into()
                }
                _ => self.arithmetic(operator, left, right)?,
            },
            Operator::Subtract | Operator::Multiply | Operator::Divide | Operator::Power => self.arithmetic(operator, left, right)?,
            Operator::And | Operator::Or | Operator::Xor => self.bits(operator, left, right)?,
            Operator::Modulo | Operator::ShiftLeft | Operator::ShiftRight => self.whole(operator, left, right)?,
            _ => return Err(self.unknown("Compute", operator.name())),
        })
    }

    fn arithmetic(&mut self, operator: Operator, left: &Value, right: &Value) -> Outcome<Value> {
        let a = self.number(left, right, left, operator)?;
        let b = self.number(left, right, right, operator)?;
        if operator == Operator::Divide && matches!(b, Value::Int(0) | Value::Float(0.0)) {
            return Err(self.throw("DivisionByZeroError", "Division by zero"));
        }

        Ok(match (&a, &b) {
            (Value::Int(a), Value::Int(b)) => integers(operator, *a, *b),
            _ => {
                let (a, b) = (self.float(&a)?, self.float(&b)?);

                Value::Float(match operator {
                    Operator::Add => a + b,
                    Operator::Subtract => a - b,
                    Operator::Multiply => a * b,
                    Operator::Divide => a / b,
                    _ => a.powf(b),
                })
            }
        })
    }

    fn number(&mut self, left: &Value, right: &Value, value: &Value, operator: Operator) -> Outcome<Value> {
        Ok(match value {
            Value::Int(_) | Value::Float(_) => value.clone(),
            Value::Null => Value::Int(0),
            Value::Bool(value) => Value::Int(i64::from(*value)),
            Value::Text(text) => match numeric(text) {
                Some((number, is_followed)) => {
                    if is_followed {
                        self.warn("A non-numeric value encountered")?;
                    }

                    number
                }
                None => return Err(refusal(self, left, right, operator)),
            },
            _ => return Err(refusal(self, left, right, operator)),
        })
    }

    fn whole_number(&mut self, left: &Value, right: &Value, value: &Value, operator: Operator) -> Outcome<i64> {
        let number = self.number(left, right, value, operator)?;
        let Value::Float(float) = number else { return self.integer(&number) };
        if !has_exact_integer(float) {
            let source = match value {
                Value::Text(text) => format!("float-string \"{}\"", String::from_utf8_lossy(text)),
                _ => format!("float {}", crate::number::exact_text(float)),
            };
            self.deprecate(format!("Implicit conversion from {source} to int loses precision"))?;
        }

        match value {
            Value::Text(_) => self.integer(value),
            _ => Ok(integer_of(float)),
        }
    }

    fn whole(&mut self, operator: Operator, left: &Value, right: &Value) -> Outcome<Value> {
        let a = self.whole_number(left, right, left, operator)?;
        let b = self.whole_number(left, right, right, operator)?;
        if operator == Operator::Modulo {
            return if b == 0 { Err(self.throw("DivisionByZeroError", "Modulo by zero")) } else { Ok(Value::Int(a.wrapping_rem(b))) };
        }
        if b < 0 {
            return Err(self.throw("ArithmeticError", "Bit shift by negative number"));
        }
        let shift = b.min(64) as u32;

        Ok(Value::Int(match operator {
            Operator::ShiftLeft => a.checked_shl(shift).unwrap_or(0),
            _ => a >> shift.min(63),
        }))
    }

    fn bits(&mut self, operator: Operator, left: &Value, right: &Value) -> Outcome<Value> {
        if let (Value::Text(a), Value::Text(b)) = (left, right) {
            let paired = a.iter().zip(b.iter());

            return Ok(Value::Text(match operator {
                Operator::And => paired.map(|(a, b)| a & b).collect(),
                Operator::Xor => paired.map(|(a, b)| a ^ b).collect(),
                _ => {
                    let longer = if a.len() > b.len() { a } else { b };
                    let common = a.len().min(b.len());

                    paired.map(|(a, b)| a | b).chain(longer[common..].iter().copied()).collect()
                }
            }));
        }
        let a = self.whole_number(left, right, left, operator)?;
        let b = self.whole_number(left, right, right, operator)?;

        Ok(Value::Int(match operator {
            Operator::And => a & b,
            Operator::Or => a | b,
            _ => a ^ b,
        }))
    }

    fn complement(&mut self, value: &Value) -> Outcome<Value> {
        match value {
            Value::Int(number) => Ok(Value::Int(!number)),
            Value::Float(number) => {
                if !has_exact_integer(*number) {
                    self.deprecate(format!("Implicit conversion from float {} to int loses precision", crate::number::exact_text(*number)))?;
                }

                Ok(Value::Int(!integer_of(*number)))
            }
            Value::Text(text) => Ok(Value::Text(text.iter().map(|byte| !byte).collect())),
            _ => Err(self.type_error(format!("Cannot perform bitwise not on {}", value.value_name()))),
        }
    }

    fn increment(&mut self, value: Value) -> Outcome<Value> {
        Ok(match value {
            Value::Null => Value::Int(1),
            Value::Bool(_) => {
                self.warn("Increment on type bool has no effect, this will change in the next major version of PHP")?;

                value
            }
            Value::Int(number) => number.checked_add(1).map_or(Value::Float(number as f64 + 1.0), Value::Int),
            Value::Float(number) => Value::Float(number + 1.0),
            Value::Text(text) => match numeric(&text) {
                Some((number, false)) => self.increment(number)?,
                _ => {
                    if text.is_empty() || !text.iter().all(u8::is_ascii_alphanumeric) {
                        self.deprecate("Increment on non-alphanumeric string is deprecated")?;
                    }

                    if text.is_empty() { "1".into() } else { Value::Text(next_text(&text).into()) }
                }
            },
            _ => return Err(self.type_error(format!("Cannot increment {}", value.type_name()))),
        })
    }

    fn decrement(&mut self, value: Value) -> Outcome<Value> {
        Ok(match value {
            Value::Null | Value::Bool(_) => {
                self.warn(format!("Decrement on type {} has no effect, this will change in the next major version of PHP", value.kind()))?;

                value
            }
            Value::Int(number) => number.checked_sub(1).map_or(Value::Float(number as f64 - 1.0), Value::Int),
            Value::Float(number) => Value::Float(number - 1.0),
            Value::Text(ref text) => match numeric(text) {
                Some((number, false)) => self.decrement(number)?,
                _ if text.is_empty() => {
                    self.deprecate("Decrement on empty string is deprecated as non-numeric")?;

                    Value::Int(-1)
                }
                _ => {
                    self.deprecate("Decrement on non-numeric string has no effect and is deprecated")?;

                    value
                }
            },
            _ => return Err(self.type_error(format!("Cannot decrement {}", value.type_name()))),
        })
    }

    fn spread(&mut self, array: &Value, source: &Value) -> Outcome<Value> {
        let Value::Array(array) = array else { return Err(self.unknown("VariadicArrayElement", "no array")) };
        let mut result = Array::clone(array);
        for (key, slot) in self.elements(source, "Error")? {
            match key {
                Value::Text(text) => result.insert(Key::text(&text), Slot::Value(slot.value())),
                Value::Int(_) => {
                    if !result.push(Slot::Value(slot.value())) {
                        return Err(self.error("Cannot add element to the array as the next element is already occupied"));
                    }
                }
                _ => return Err(self.error("Keys must be of type int|string during array unpacking")),
            }
        }

        Ok(result.into())
    }

    fn errors_of(&self, error: &Object) -> Vec<Object> {
        let mut errors: Vec<Object> = vec![];
        let mut next = Some(error.clone());
        while let Some(error) = next.filter(|error| !errors.iter().any(|known| Rc::ptr_eq(known, error))) {
            next = if let Value::Object(previous) = self.root_field(&error, "previous") { Some(previous) } else { None };
            errors.push(error);
        }

        errors
    }

    pub fn chain(&mut self, later: &Value, earlier: &Value) {
        let (Value::Object(later), Value::Object(earlier)) = (later, earlier) else { return };
        let (errors, known) = (self.errors_of(later), self.errors_of(earlier));
        let is_known = errors.iter().any(|error| known.iter().any(|known| Rc::ptr_eq(known, error)));
        if let Some(last) = errors.last().filter(|_| !is_known) {
            self.set_root_field(last, "previous", Value::Object(earlier.clone()));
        }
    }

    pub fn clone_object(&mut self, value: &Value) -> Outcome<Value> {
        let Value::Object(object) = value else { return Err(self.error("__clone method called on non-object")) };
        let class = object.class.clone();
        let is_open = object.generator().is_none() && class.kind() != twa_php::declaration::ClassKind::Enum;
        if !is_open {
            return Err(self.error(format!("Trying to clone an uncloneable object of class {}", title(&class.name))));
        }
        let method = class.method("__clone").cloned();
        if let Some(method) = &method {
            self.check_visible(method, &class, "__clone")?;
        }
        let fields: Vec<Field> = object.fields.borrow().clone();
        let inner = object.closure().map_or(Inner::None, Inner::Closure);
        let copy = Instance::create(class, fields, inner);
        *copy.extra.borrow_mut() = object.extra.borrow().clone();
        if let Some(method) = method {
            let is_open = |position: &usize| copy.class.slots[*position].flags.is_readonly;
            let reopened: Vec<_> = (0..copy.class.slots.len()).filter(is_open).collect();
            copy.reopened.replace(reopened);
            let result = self.invoke_method(&copy, &method, vec![].into());
            copy.reopened.take();
            result?;
        }

        Ok(Value::Object(copy))
    }
}

fn integers(operator: Operator, a: i64, b: i64) -> Value {
    let (exact, float) = match operator {
        Operator::Add => (a.checked_add(b), a as f64 + b as f64),
        Operator::Subtract => (a.checked_sub(b), a as f64 - b as f64),
        Operator::Multiply => (a.checked_mul(b), a as f64 * b as f64),
        Operator::Divide => ((a.checked_rem(b) == Some(0)).then(|| a / b), a as f64 / b as f64),
        _ => (u32::try_from(b).ok().and_then(|b| a.checked_pow(b)), (a as f64).powf(b as f64)),
    };

    exact.map_or(Value::Float(float), Value::Int)
}

fn next_text(text: &[u8]) -> Vec<u8> {
    let mut result = text.to_vec();
    for position in (0..result.len()).rev() {
        let byte = result[position];
        result[position] = match byte {
            b'z' => b'a',
            b'Z' => b'A',
            b'9' => b'0',
            byte if byte.is_ascii_alphanumeric() => {
                result[position] += 1;

                return result;
            }
            _ => return result,
        };
        let is_first = position == 0 || !result[position - 1].is_ascii_alphanumeric();
        if is_first && position == 0 {
            result.insert(0, if byte == b'9' { b'1' } else { result[0] });

            return result;
        }
    }

    result
}
