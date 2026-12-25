use super::operators::{Mode, Operator};
use twa_ir::graph::Row;

pub fn error(row: &Row) -> Option<&'static str> {
    match (Operator::of(row), Mode::of(row)) {
        (Some(operator), _) => of_operator(operator),
        (_, Some(Mode::Property)) => Some("(IF {0} = Uninitialized THEN Raised(\"Error\", Opaque) ELSE Null)"),
        (_, Some(_)) => None,
        _ => of_function(&row.name),
    }
}

fn of_operator(operator: Operator) -> Option<&'static str> {
    Some(match operator {
        Operator::Add => "ArithmeticError({0}, {1}, \"+\")",
        Operator::Subtract => "ArithmeticError({0}, {1}, \"-\")",
        Operator::Multiply => "ArithmeticError({0}, {1}, \"*\")",
        Operator::Divide => "DivisionError({0}, {1}, \"/\", \"Division by zero\")",
        Operator::Modulo => "DivisionError({0}, {1}, \"%\", \"Modulo by zero\")",
        Operator::Plus => "ArithmeticError({0}, 1, \"*\")",
        Operator::Negate => "ArithmeticError({0}, -1, \"*\")",
        Operator::Concat => "JoinedError({0}, {1})",
        Operator::ToText | Operator::Echo => "TextError({0})",
        Operator::Equal | Operator::NotEqual | Operator::Less | Operator::LessOrEqual => "ComparedError({0}, {1})",
        Operator::Unmatched => "Raised(\"UnhandledMatchError\", KnownUnmatched({0}))",
        Operator::WithElement => "KeyError({1})",
        Operator::Map => "PairsError({*})",
        Operator::WithLast => "NextKeyError({0})",
        Operator::NoObject => "Raised(\"Error\", NoObjectMessage({0}, {1}))",
        _ => return None,
    })
}

fn of_function(name: &str) -> Option<&'static str> {
    Some(match name {
        "array_fill_keys" => "ArgumentError({0}, {\"array\"}, \"array_fill_keys(): Argument #1 ($keys) must be of type array, \")",
        "array_first" => "ArgumentError({0}, {\"array\"}, \"array_first(): Argument #1 ($array) must be of type array, \")",
        "array_keys" => "ArgumentError({0}, {\"array\"}, \"array_keys(): Argument #1 ($array) must be of type array, \")",
        "array_shift" => "ArgumentError({0}, {\"array\"}, \"array_shift(): Argument #1 ($array) must be of type array, \")",
        "array_unique" => "ArgumentError({0}, {\"array\"}, \"array_unique(): Argument #1 ($array) must be of type array, \")",
        "array_values" => "ArgumentError({0}, {\"array\"}, \"array_values(): Argument #1 ($array) must be of type array, \")",
        "in_array" => "ArgumentError({1}, {\"array\"}, \"in_array(): Argument #2 ($haystack) must be of type array, \")",
        "sort" => "ArgumentError({0}, {\"array\"}, \"sort(): Argument #1 ($array) must be of type array, \")",
        "count" => "CountError({*})",
        "array_slice" => "ErrorOfUnknown(KnownSlice({*}))",
        "range" => "ErrorOfUnknown(KnownRange({*}))",
        "array_key_exists" => "ErrorOfUnknown(KnownHasKey({0}, {1}))",
        "implode" | "join" => "ErrorOfUnknown(KnownImplode({*}))",
        "sprintf" => "ErrorOfUnknown(KnownFormat({*}))",
        "substr" => "ErrorOfUnknown(KnownPart({*}))",
        _ => return None,
    })
}
