use super::operators::outside_the_range;
use super::{Compiler, OPAQUE, unsupported};
use crate::ast::{Argument, Expr, Node};
use crate::compiler::place;
use crate::error::Result;
use crate::routine::Frame;
use crate::tla;
use crate::types::Kind;
use serde_json::Value;
use std::rc::Rc;

impl<'a> Compiler<'a> {
    pub(crate) fn interval(&mut self, expression: &Expr, frame: &Rc<Frame>) -> Result<[String; 2]> {
        let kind = self.types.of(expression, &frame.environment)?;
        let constant = match &expression.node {
            Node::StaticProperty { class, name } if !kind.is_opaque() => match self.types.static_property(&expression.at, class, name, &frame.environment)? {
                Value::String(text) => constant_interval(&Expr { at: expression.at.clone(), node: Node::String(text) }),
                _ => None,
            },
            _ => constant_interval(expression),
        };
        let (seconds, milliseconds) = match constant {
            Some(total) => match i64::try_from(total / 1000) {
                Ok(seconds) if tla::outside_the_model(&seconds.into()).is_none() => (seconds.to_string(), (total % 1000).to_string()),
                _ => return Err(outside_the_range(&expression.at)),
            },
            None if kind.is_opaque() => {
                self.assume(format!(
                    "The tool does not know the duration of the timer in {}. It assumes that the duration is not negative.",
                    place(&expression.at)
                ));
                (self.opaque(&[expression], frame)?, OPAQUE.into())
            }
            None if kind.kind == Kind::Int => {
                let value = self.expression(expression, frame)?;
                (if kind.nullable { format!("(IF {value} = Null THEN 0 ELSE {value})") } else { value }, "0".into())
            }
            None => return unsupported(&expression.at, "interval"),
        };

        Ok([seconds, milliseconds])
    }
}

pub(crate) fn constant_interval(expression: &Expr) -> Option<i128> {
    match &expression.node {
        Node::Int(seconds) => Some(seconds_interval(*seconds)),
        Node::Negate(value) => match value.node {
            Node::Int(seconds) => Some(seconds_interval(-seconds)),
            _ => None,
        },
        Node::String(text) => {
            let words: Vec<_> = text.split_whitespace().collect();
            let mut pairs = words.chunks(2).map(|pair| match pair {
                [number, unit] => Some(i128::from(number.parse::<i64>().ok()?) * milliseconds(unit)?),
                _ => None,
            });
            pairs.try_fold(0, |total: i128, pair| total.checked_add(pair?)).filter(|_| !words.is_empty())
        }
        Node::StaticMethod { class, name, arguments } if class == "DateInterval" && name == "createFromDateString" => {
            arguments.first().and_then(|argument| constant_interval(&argument.value))
        }
        Node::StaticMethod { class, name, arguments } if class == "Carbon\\CarbonInterval" => match &arguments[..] {
            [Argument { value: Expr { node: Node::Int(number), .. }, .. }] => Some(i128::from(*number) * milliseconds(name)?),
            _ => None,
        },
        _ => None,
    }
}

pub(crate) fn seconds_interval(seconds: i64) -> i128 {
    let seconds = i128::from(seconds);
    if seconds >= 0 {
        return seconds * 1000;
    }
    let minutes = seconds.div_euclid(60);
    let hours = minutes.div_euclid(60);
    let days = hours.div_euclid(24);
    let days = if days % 7 == 0 { days } else { days % 7 };
    (days * 86_400 + hours % 24 * 3600 + minutes % 60 * 60 + seconds % 60) * 1000
}

pub(super) fn milliseconds(unit: &str) -> Option<i128> {
    Some(match unit.trim_end_matches('s') {
        "millisecond" => 1,
        "second" => 1000,
        "minute" => 60_000,
        "hour" => 3_600_000,
        "day" => 86_400_000,
        "week" => 604_800_000,
        _ => return None,
    })
}
