use super::{Argument, Base, Block, Constant, Creation, End, FunctionId, Instruction, LateForm, Link, Nothing, Operand, Place, Reach, Routine, Step};
use std::fmt::{Display, Formatter, Result};

fn joined<T: Display>(items: &[T]) -> String {
    items.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ")
}

impl Display for Nothing {
    fn fmt(&self, _: &mut Formatter<'_>) -> Result {
        match *self {}
    }
}

impl Display for Constant {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        match self {
            Self::Absent => formatter.write_str("absent"),
            Self::Null => formatter.write_str("null"),
            Self::Bool(value) => write!(formatter, "{value}"),
            Self::Int(value) => write!(formatter, "{value}"),
            Self::Float(value) => write!(formatter, "{:?}", value.0),
            Self::Text(text) => write!(formatter, "{:?}", String::from_utf8_lossy(text)),
        }
    }
}

impl Display for FunctionId {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        write!(formatter, "f{}", self.0)
    }
}

impl Display for Operand {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        match self {
            Self::Register(register) => write!(formatter, "r{register}"),
            Self::Slot(slot) => write!(formatter, "s{slot}"),
            Self::Constant(constant) => constant.fmt(formatter),
            Self::Function(function) => function.fmt(formatter),
        }
    }
}

impl<Late: LateForm> Display for Place<Late> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        match &self.base {
            Base::Slot(slot) => write!(formatter, "s{slot}"),
            Base::Global(name) => write!(formatter, "global {name}"),
            Base::Value(operand) => operand.fmt(formatter),
            Base::Late(base) => write!(formatter, "late {base}"),
        }?;
        for link in &self.links {
            match link {
                Link::Index(key) => write!(formatter, "[{key}]"),
                Link::Append => formatter.write_str("[]"),
                Link::Field(name) => write!(formatter, ".{name}"),
            }?;
        }

        Ok(())
    }
}

impl Display for Argument {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        match self {
            Self::Value(value) => value.fmt(formatter),
            Self::Named(name, value) => write!(formatter, "{name}: {value}"),
            Self::Spread(value) => write!(formatter, "...{value}"),
        }
    }
}

impl Display for Creation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        match self {
            Self::Object { class, fields } => {
                let fields: Vec<_> = fields.iter().map(|(name, value)| format!("{name}: {value}")).collect();

                write!(formatter, "object {class} {}", fields.join(", "))
            }
            Self::Closure { function, captures } => write!(formatter, "closure {function} {}", joined(captures)),
            Self::Method { owner, targets } => {
                let targets: Vec<_> = targets.iter().map(|(class, function)| format!("{class}: {function}")).collect();

                write!(formatter, "method {owner} {}", targets.join(", "))
            }
        }
    }
}

impl<Late: LateForm> Display for Instruction<Late> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        match self {
            Self::Load(place, access) => write!(formatter, "load {place} {}", access.name),
            Self::Store(place, value) => write!(formatter, "store {place} {value}"),
            Self::Refer(place) => write!(formatter, "refer {place}"),
            Self::Bind(place, cell) => write!(formatter, "bind {place} {cell}"),
            Self::Unset(place) => write!(formatter, "unset {place}"),
            Self::Compute(row, operands) => write!(formatter, "{} {}", row.name, joined(operands)),
            Self::New(creation) => write!(formatter, "new {creation}"),
            Self::Call(target, arguments) => write!(formatter, "call {target} ({})", joined(arguments)),
            Self::Unknown { kind, reason, reach } => {
                let reach = match reach {
                    Reach::Nothing => "nothing".into(),
                    Reach::Values(values) => joined(values),
                    Reach::Places(values, places) => {
                        let places: Vec<_> = places.iter().map(ToString::to_string).collect();

                        format!("{} and places {}", joined(values), places.join(", "))
                    }
                    Reach::Frame => "frame".into(),
                };

                write!(formatter, "unknown {kind} ({reason}) reaches {reach}")
            }
            Self::Late(late) => write!(formatter, "late {late}"),
        }
    }
}

impl Display for End {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        match self {
            Self::Jump(next) => write!(formatter, "jump b{next}"),
            Self::Branch { condition, then, otherwise } => write!(formatter, "branch {condition} b{then} b{otherwise}"),
            Self::Suspend { value, key, delegates, into, next } => {
                let word = if *delegates { "delegate" } else { "suspend" };
                let key = key.as_ref().map_or_else(String::new, |key| format!("{key} => "));

                write!(formatter, "r{into} = {word} {key}{value} b{next}")
            }
            Self::Return(value) => write!(formatter, "return {value}"),
            Self::Throw(value) => write!(formatter, "throw {value}"),
            Self::Exit(value) => write!(formatter, "exit {value}"),
        }
    }
}

impl<Late: LateForm> Display for Step<Late> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        if let Some(into) = self.into {
            write!(formatter, "r{into} = ")?;
        }

        self.instruction.fmt(formatter)
    }
}

impl<Late: LateForm> Display for Block<Late> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        for (word, target) in [("error r", self.error), ("handler b", self.handler), ("abandon b", self.abandon)] {
            if let Some(target) = target {
                write!(formatter, " {word}{target}")?;
            }
        }
        writeln!(formatter)?;
        for step in &self.steps {
            writeln!(formatter, "    {}: {step}", step.line)?;
        }

        writeln!(formatter, "    {}: {}", self.line, self.end)
    }
}

impl<Late: LateForm> Display for Routine<Late> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        let word = if self.is_coroutine { "coroutine" } else { "routine" };
        writeln!(formatter, "{word} {} [{}]", self.name, self.slots.join(", "))?;
        for (id, block) in self.blocks.iter().enumerate() {
            write!(formatter, "  b{id}{block}")?;
        }

        Ok(())
    }
}
