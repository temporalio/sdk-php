use super::elements::holds;
use super::functions::{Function, function_of};
use super::operators::Operator;
use super::types::Types;
use twa_ir::graph::Row;
use twa_ir::value::Content;

const WRITERS: [&str; 3] = ["ini_set", "ini_alter", "ini_restore"];
const LOCALE_WRITER: &str = "setlocale";
const PATTERN_FUNCTIONS: &str = "preg_";
const CALENDAR_FUNCTIONS: &str = "intl";
const NUMBERS_OF_TEXTS: &str = "json_encode";
const LOCALE_FUNCTIONS: [&str; 2] = ["sprintf", "vsprintf"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Setting {
    FloatText,
    Patterns,
    Calendars,
    Locale,
}

impl Setting {
    pub const ALL: [Self; 4] = [Self::FloatText, Self::Patterns, Self::Calendars, Self::Locale];

    pub fn is_writer(function: &str) -> bool {
        function == LOCALE_WRITER || WRITERS.contains(&function)
    }

    pub fn is_written(self, function: &str, name: Option<&str>) -> bool {
        match (function == LOCALE_WRITER, name) {
            (is_locale, None) => is_locale == (self == Self::Locale),
            (true, Some(_)) => self == Self::Locale,
            (false, Some("precision" | "serialize_precision")) => self == Self::FloatText,
            (false, Some("intl.use_exceptions")) => self == Self::Calendars,
            (false, Some(name)) => self == Self::Patterns && name.starts_with("pcre."),
        }
    }

    pub fn is_used(self, row: &Row) -> bool {
        match (self, Operator::of(row), function_of(row)) {
            (Self::FloatText, Some(operator), _) => writes_text(operator) || compares(operator),
            (Self::FloatText, _, Some(_)) => true,
            (Self::Patterns, _, Some((function, _))) => function.is_of_library() || function.name().starts_with(PATTERN_FUNCTIONS),
            (Self::Calendars, _, Some((function, _))) => function.name().starts_with(CALENDAR_FUNCTIONS),
            (Self::Locale, _, Some((function, _))) => LOCALE_FUNCTIONS.contains(&function.name()),
            _ => false,
        }
    }

    pub fn can_fail(self, row: &Row) -> bool {
        match self {
            Self::Patterns => function_of(row).is_some_and(|(function, _)| function.is_of_library()),
            Self::Calendars => self.is_used(row),
            Self::FloatText | Self::Locale => false,
        }
    }

    pub fn is_read(self, row: &Row, operands: &[Content]) -> bool {
        let has = |types: Types| operands.iter().any(|operand| holds(operand, types));

        self.is_used(row)
            && match (self, Operator::of(row), function_of(row)) {
                (Self::FloatText, Some(operator), _) => has(Types::FLOAT) && (writes_text(operator) || has(Types::TEXT)),
                (Self::FloatText, _, Some((function, _))) => gets_float(function, operands),
                _ => true,
            }
    }
}

fn writes_text(operator: Operator) -> bool {
    matches!(operator, Operator::Concat | Operator::ToText | Operator::Typed | Operator::Converted | Operator::Throwable)
}

fn compares(operator: Operator) -> bool {
    matches!(operator, Operator::Equal | Operator::NotEqual | Operator::Less | Operator::LessOrEqual | Operator::Compare)
}

fn gets_float(function: Function, operands: &[Content]) -> bool {
    let first = usize::from(function.has_receiver());
    let written = if function.name() == NUMBERS_OF_TEXTS { Types::FLOAT | Types::TEXT } else { Types::FLOAT };
    let takes_more = |position: usize| function.parameter(position).is_none_or(|parameter| !parameter.declared.is_number());

    operands.iter().skip(first).enumerate().any(|(position, operand)| holds(operand, written) && takes_more(position))
}
