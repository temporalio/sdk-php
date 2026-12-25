use crate::table::{Forms, fill};

pub struct Given<'a> {
    pub state: &'a str,
    pub forms: &'a Forms,
    pub operands: &'a [String],
    pub place: String,
}

impl Given<'_> {
    pub(super) fn misuse(&self, class: &str, message: &str) -> String {
        format!("[call |-> \"throw\", value |-> [place |-> {}] @@ Throwable({class}, {message}, Null), misused |-> TRUE]", self.place)
    }

    pub(super) fn operand(&self, position: usize) -> &str {
        self.operands.get(position).map_or("Null", String::as_str)
    }

    pub(super) fn list(&self, position: usize) -> String {
        fill(self.forms.list, self.state, &[self.operand(position)])
    }

    pub(super) fn payloads(&self, position: usize) -> String {
        if self.operand(position) == "Null" { "<<>>".into() } else { format!("Encoded({}, {})", self.state, self.list(position)) }
    }

    pub(super) fn promise(&self, position: usize) -> String {
        format!("PromiseOf({}, {})", self.state, self.operand(position))
    }

    pub(super) fn promises(&self, position: usize) -> String {
        format!("ListedPromises({}, {}, {})", self.state, self.operand(position), self.list(position))
    }

    pub(super) fn callback(&self, position: usize) -> String {
        match self.operand(position) {
            "Null" => "Null".into(),
            closure => format!("Callback({closure}, Parameters({closure}))"),
        }
    }

    pub(super) fn is(&self, position: usize, value: &str) -> Test {
        match self.operand(position) {
            operand if operand == value => Test::Known(true),
            operand if is_literal(operand) => Test::Known(false),
            operand => Test::Asked(format!("{operand} = {value}")),
        }
    }
}

pub(super) enum Test {
    Known(bool),
    Asked(String),
}

impl Test {
    pub fn choose(self, then: impl FnOnce() -> String, otherwise: impl FnOnce() -> String) -> String {
        match self {
            Self::Known(true) => then(),
            Self::Known(false) => otherwise(),
            Self::Asked(question) => format!("(IF {question} THEN {} ELSE {})", then(), otherwise()),
        }
    }

    pub fn or(self, other: Self) -> Self {
        match (self, other) {
            (Self::Known(true), _) | (_, Self::Known(true)) => Self::Known(true),
            (Self::Known(false), test) | (test, Self::Known(false)) => test,
            (Self::Asked(first), Self::Asked(second)) => Self::Asked(format!("({first} \\/ {second})")),
        }
    }

    pub fn not(self) -> Self {
        match self {
            Self::Known(is_true) => Self::Known(!is_true),
            Self::Asked(question) => Self::Asked(format!("~({question})")),
        }
    }

    pub fn text(self) -> String {
        match self {
            Self::Known(true) => "TRUE".into(),
            Self::Known(false) => "FALSE".into(),
            Self::Asked(question) => format!("({question})"),
        }
    }
}

fn is_literal(operand: &str) -> bool {
    let is_text = operand.len() > 1 && operand.starts_with('"') && operand.ends_with('"') && !operand[1..operand.len() - 1].contains('"');

    matches!(operand, "Null" | "TRUE" | "FALSE") || is_text || operand.parse::<i64>().is_ok()
}
