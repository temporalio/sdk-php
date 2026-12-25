use super::operators::Operator;
use twa_ir::graph::Row;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Risk {
    pub question: &'static str,
    pub error: &'static str,
}

const UNKNOWN_DIVISOR: &str = "(IF {1} = Opaque THEN Opaque ELSE FALSE)";

pub fn risk(row: &Row) -> Option<Risk> {
    let error = match Operator::of(row)? {
        Operator::Divide => "Raised(\"DivisionByZeroError\", \"Division by zero\")",
        Operator::Modulo => "Raised(\"DivisionByZeroError\", \"Modulo by zero\")",
        _ => return None,
    };

    Some(Risk { question: UNKNOWN_DIVISOR, error })
}
