use super::{Compiler, OPAQUE, unsupported};
use crate::ast::{Argument, At, Part};
use crate::error::Result;
use crate::format::Piece;
use crate::routine::Frame;
use crate::tla;
use crate::types::{Kind, Type};
use std::rc::Rc;

impl<'a> Compiler<'a> {
    pub(super) fn interpolated(&mut self, parts: &[Part], frame: &Rc<Frame>) -> Result<String> {
        let dynamic: Vec<_> = parts
            .iter()
            .filter_map(|part| match part {
                Part::Value(value) => Some(value),
                Part::Text(_) => None,
            })
            .collect();
        let mut is_unknown = false;
        for value in &dynamic {
            is_unknown |= self.takes_unknown_text(value, frame)?;
        }
        if is_unknown {
            return self.opaque(&dynamic, frame);
        }
        let mut values = self.operands(&dynamic, frame)?.into_iter();
        let mut result = vec![];
        for part in parts {
            result.push(match part {
                Part::Text(text) => tla::string(text),
                Part::Value(value) => {
                    let kind = self.types.of(value, &frame.environment)?;
                    text(values.next().unwrap_or_default(), &kind, &value.at)?
                }
            });
        }

        Ok(concatenate(&result))
    }

    pub(crate) fn sprintf(&mut self, pieces: &[Piece], arguments: &[Argument], values: &[String], frame: &Rc<Frame>) -> Result<String> {
        let mut parts = vec![];
        for piece in pieces {
            let (position, conversion, width, fill, is_left) = match piece {
                Piece::Text(text) if text.is_empty() => continue,
                Piece::Text(text) => {
                    parts.push(tla::string(text));
                    continue;
                }
                Piece::Value { position, conversion, width, fill, is_left } => (position + 1, *conversion, *width, *fill, *is_left),
                Piece::Unknown => return Ok(OPAQUE.into()),
            };
            let (argument, value) = (&arguments[position].value, &values[position]);
            let kind = self.types.of(argument, &frame.environment)?;
            let converted = match kind.kind {
                _ if conversion == 's' => text(value.clone(), &kind, &argument.at)?,
                _ if kind.is_opaque() => OPAQUE.into(),
                Kind::Int if kind.nullable => format!("(IF {value} = Null THEN \"0\" ELSE ToString({value}))"),
                Kind::Int => format!("ToString({value})"),
                Kind::Null => tla::string("0"),
                other => return unsupported(&argument.at, format_args!("conversion of the type {other} to an integer")),
            };
            parts.push(match width {
                _ if converted == OPAQUE => converted,
                0 => converted,
                _ if conversion == 'd' && fill == '0' => format!("ZeroPadded({converted}, {width})"),
                _ => format!("Filled({converted}, {width}, {}, {})", tla::string(&fill.to_string()), tla::boolean(is_left)),
            });
        }

        Ok(concatenate(&parts))
    }
}

pub(super) fn concatenate(parts: &[String]) -> String {
    match parts {
        [] => tla::string(""),
        _ if parts.iter().any(|part| part == OPAQUE) => OPAQUE.into(),
        [part] => part.clone(),
        _ => format!("({})", parts.join(" \\o ")),
    }
}

pub(super) fn text(value: String, kind: &Type, at: &At) -> Result<String> {
    Ok(match kind.kind {
        _ if kind.is_opaque() => OPAQUE.into(),
        Kind::String if kind.nullable => format!("(IF {value} = Null THEN \"\" ELSE {value})"),
        Kind::String => value,
        Kind::Int if !kind.nullable => format!("ToString({value})"),
        Kind::Bool => format!("(IF {value} = TRUE THEN \"1\" ELSE \"\")"),
        Kind::Null => tla::string(""),
        Kind::Mixed | Kind::Never => format!("Text({value})"),
        other => return unsupported(at, format_args!("conversion of the type {other} to a string")),
    })
}
