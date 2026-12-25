use super::source::text;
use crate::ast::Node;
use mago_names::ResolvedNames;
use mago_syntax::cst::{self};
use std::collections::HashMap;

pub(super) fn collect_constants<'a>(statements: &[cst::Statement<'a>], names: &ResolvedNames, constants: &mut HashMap<String, &'a cst::Expression<'a>>) {
    for statement in statements {
        match statement {
            cst::Statement::Namespace(namespace) => match &namespace.body {
                cst::NamespaceBody::Implicit(body) => collect_constants(body.statements.as_slice(), names, constants),
                cst::NamespaceBody::BraceDelimited(body) => collect_constants(body.statements.as_slice(), names, constants),
            },
            cst::Statement::Constant(constant) => {
                for item in constant.items.iter() {
                    constants.entry(text(names.get(&item.name)).trim_start_matches('\\').to_string()).or_insert(item.value);
                }
            }
            cst::Statement::Expression(statement) => {
                if let cst::Expression::Call(cst::Call::Function(call)) = statement.expression
                    && let cst::Expression::Identifier(function) = call.function
                    && function.last_segment().eq_ignore_ascii_case(b"define")
                    && let [cst::Argument::Positional(name), cst::Argument::Positional(value)] = call.argument_list.arguments.as_slice()
                    && let cst::Expression::Literal(cst::Literal::String(cst::LiteralString { value: Some(name), .. })) = name.value
                    && let Ok(name) = std::str::from_utf8(name)
                {
                    constants.entry(name.trim_start_matches('\\').to_string()).or_insert(value.value);
                }
            }
            _ => {}
        }
    }
}

pub(super) fn predefined(name: &str) -> Option<Node> {
    Some(match name {
        "PHP_EOL" => Node::String("\n".into()),
        "DIRECTORY_SEPARATOR" => Node::String("/".into()),
        "DATE_ATOM" | "DATE_RFC3339" | "DATE_W3C" => Node::String("Y-m-d\\TH:i:sP".into()),
        "PHP_INT_MAX" => Node::Int(i64::MAX),
        "PHP_INT_MIN" => Node::Int(i64::MIN),
        "PHP_INT_SIZE" => Node::Int(8),
        "ARRAY_FILTER_USE_BOTH" | "SORT_NUMERIC" | "COUNT_RECURSIVE" | "STR_PAD_RIGHT" | "PREG_SPLIT_NO_EMPTY" => Node::Int(1),
        "ARRAY_FILTER_USE_KEY" | "SORT_STRING" | "STR_PAD_BOTH" => Node::Int(2),
        "SORT_REGULAR" | "STR_PAD_LEFT" => Node::Int(0),
        "SORT_FLAG_CASE" => Node::Int(8),
        "JSON_UNESCAPED_SLASHES" => Node::Int(64),
        "JSON_PRETTY_PRINT" => Node::Int(128),
        "JSON_UNESCAPED_UNICODE" => Node::Int(256),
        "JSON_THROW_ON_ERROR" => Node::Int(4_194_304),
        "M_PI" | "M_E" | "NAN" | "INF" | "PHP_FLOAT_EPSILON" | "PHP_FLOAT_MAX" | "PHP_FLOAT_MIN" => Node::Float(name.into()),
        _ => return None,
    })
}
