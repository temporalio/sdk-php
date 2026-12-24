use super::compiler::place;
use crate::ast::At;

pub fn not_null(value: &str, read: &str, at: &At) -> String {
    let message = crate::tla::string(&format!("The code reads the value null as an enum in {}", place(at)));

    format!("(IF {value} = Null /\\ Assert(FALSE, {message}) THEN Null ELSE {read})")
}
