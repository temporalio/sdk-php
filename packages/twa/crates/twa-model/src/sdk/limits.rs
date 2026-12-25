use super::given::Given;
use super::operation::Kind;

pub(super) fn limits(given: &Given, kind: Kind, timeouts: usize, attempts: usize, exceptions: usize) -> String {
    let timeouts: String = (timeouts..).take(kind.timeouts().len()).map(|position| format!(", {}", given.operand(position))).collect();
    let exceptions = match given.operand(exceptions) {
        "Null" => "<<>>".into(),
        operand => format!("(IF {operand} = Null THEN <<>> ELSE IF {operand} = Opaque THEN <<Opaque>> ELSE {})", given.list(exceptions)),
    };

    format!("<<\"{kind:?}\"{timeouts}, {}, {exceptions}>>", given.operand(attempts))
}
