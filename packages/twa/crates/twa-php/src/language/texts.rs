use super::errors::error;
use super::operators::{Mode, Operator};
use super::risks::{Risk, risk};
use twa_ir::graph::Row;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Text {
    pub value: &'static str,
    pub error: Option<&'static str>,
    pub risk: Option<Risk>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Places {
    pub read_key: &'static str,
    pub write_key: &'static str,
    pub append: &'static str,
    pub remove_key: &'static str,
    pub read_field: &'static str,
}

pub const ABSENT: &str = "Uninitialized";
pub const PLACES: Places = Places {
    read_key: "KnownElement({0}, {1})",
    write_key: "WithElement({0}, {1}, {2})",
    append: "WithLast({0}, {1})",
    remove_key: "WithoutElement({0}, {1})",
    read_field: "KnownElement({0}, {1})",
};

pub fn text(row: &Row) -> Option<Text> {
    let value = match (Operator::of(row), Mode::of(row)) {
        (Some(operator), _) => of_operator(operator)?,
        (_, Some(mode)) => of_mode(mode)?,
        _ => of_function(&row.name)?,
    };

    Some(Text { value, error: error(row), risk: risk(row) })
}

fn of_operator(operator: Operator) -> Option<&'static str> {
    Some(match operator {
        Operator::Add => "KnownSum({0}, {1})",
        Operator::Subtract => "KnownDifference({0}, {1})",
        Operator::Multiply => "KnownProduct({0}, {1})",
        Operator::Divide => "KnownQuotient({0}, {1})",
        Operator::Modulo => "KnownRemainder({0}, {1})",
        Operator::Plus => "KnownSum({0}, 0)",
        Operator::Negate => "KnownNegative({0})",
        Operator::Increment => "KnownSum({0}, 1)",
        Operator::Decrement => "KnownDecrement({0})",
        Operator::Concat => "KnownJoined({0}, {1})",
        Operator::Equal => "KnownEqual({0}, {1})",
        Operator::NotEqual => "KnownNegation(KnownEqual({0}, {1}))",
        Operator::Identical => "KnownSame({0}, {1})",
        Operator::NotIdentical => "KnownNegation(KnownSame({0}, {1}))",
        Operator::Less => "KnownLess({0}, {1})",
        Operator::LessOrEqual => "KnownLessOrEqual({0}, {1})",
        Operator::Not => "KnownNegation(KnownTruth({0}))",
        Operator::LogicalXor => "KnownDifferent({0}, {1})",
        Operator::ToBool => "KnownTruth({0})",
        Operator::ToText => "KnownText({0})",
        Operator::ToInt => "KnownInteger({0})",
        Operator::ToNull | Operator::Echo | Operator::Unmatched | Operator::NoObject => "Null",
        Operator::IsNull => "KnownSame(Initialized({0}), Null)",
        Operator::Copy | Operator::Claimed | Operator::Typed | Operator::Offset => "{0}",
        Operator::Array => "List({*})",
        Operator::Map => "Pairs({*})",
        Operator::WithElement => PLACES.write_key,
        Operator::WithLast => PLACES.append,
        Operator::Throwable => "Throwable({0}, {1}, {2})",
        Operator::InstanceOf => "IsInstance({s}, {0}, {{+}}, Subclasses)",
        Operator::Items => "KnownItems({0})",
        Operator::Count => "KnownCount({0})",
        Operator::ItemAt => "KnownItem({0}, {1})",
        Operator::KeyAt => "KnownKey({0}, {1})",
        _ => return None,
    })
}

fn of_mode(mode: Mode) -> Option<&'static str> {
    Some(match mode {
        Mode::Value | Mode::Quiet | Mode::Update | Mode::Step | Mode::List | Mode::Property => "Initialized({0})",
        Mode::IsSet => "KnownNegation(KnownSame(Initialized({0}), Null))",
        Mode::IsEmpty => "KnownNegation(KnownTruth(Initialized({0})))",
        Mode::Exists => "KnownNegation(KnownSame({0}, Uninitialized))",
        Mode::Raw => "{0}",
    })
}

fn of_function(name: &str) -> Option<&'static str> {
    Some(match name {
        "array_fill_keys" => "KnownFilled({0}, {1})",
        "array_first" | "array_shift" => "KnownFirst({0})",
        "array_key_exists" => "KnownHasKey({0}, {1})",
        "array_keys" => "KnownKeys({*})",
        "array_shift &0" => "WithoutFirst({0})",
        "array_slice" => "KnownSlice({*})",
        "array_unique" => "KnownUnique({*})",
        "array_values" => "KnownValues({0})",
        "count" => "KnownSize({*})",
        "error::getmessage" | "exception::getmessage" | "throwable::getmessage" => "KnownField({s}, {0}, \"message\")",
        "error::getprevious" | "exception::getprevious" | "throwable::getprevious" => "KnownField({s}, {0}, \"previous\")",
        "error::getcode" | "exception::getcode" | "throwable::getcode" => "KnownField({s}, {0}, \"code\")",
        "implode" | "join" => "KnownImplode({*})",
        "in_array" => "KnownIn({*})",
        "is_array" => "KnownKind({0}, {\"array\"})",
        "is_bool" => "KnownKind({0}, {\"bool\"})",
        "is_int" => "KnownKind({0}, {\"int\"})",
        "is_null" => "KnownKind({0}, {\"null\"})",
        "is_object" => "KnownKind({0}, {\"object\"})",
        "is_scalar" => "KnownKind({0}, {\"bool\", \"int\", \"string\"})",
        "is_string" => "KnownKind({0}, {\"string\"})",
        "range" => "KnownRange({*})",
        "sort" => "TRUE",
        "sort &0" => "KnownSorted({*})",
        "sprintf" => "KnownFormat({*})",
        "substr" => "KnownPart({*})",
        _ => return None,
    })
}
