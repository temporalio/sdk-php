use twa_ir::graph::{FunctionId, Name, Operand, Row};

#[derive(Clone, Copy, Debug)]
pub struct Text {
    pub value: &'static str,
    pub error: Option<&'static str>,
    pub risk: Option<Risk>,
}

#[derive(Clone, Copy, Debug)]
pub struct Risk {
    pub question: &'static str,
    pub error: &'static str,
}

#[derive(Clone, Copy, Debug)]
pub struct Places {
    pub read_key: &'static str,
    pub write_key: &'static str,
    pub append: &'static str,
    pub remove_key: &'static str,
    pub read_field: &'static str,
}

#[derive(Clone, Copy, Debug)]
pub struct Forms {
    pub places: Places,
    pub absent: &'static str,
    pub list: &'static str,
    pub new_list: &'static str,
    pub payload: &'static str,
}

pub trait Table {
    fn text(&self, row: &Row) -> Option<Text>;

    fn forms(&self) -> Forms;

    fn public_fields(&self, class: &str) -> Vec<Name>;

    fn tested_classes(&self, row: &Row, operands: &[Operand]) -> Option<Vec<String>> {
        let _ = (row, operands);

        None
    }

    fn is_lasting(&self, row: &Row) -> bool {
        let _ = row;

        true
    }

    fn refused(&self, row: &Row) -> Option<&'static str> {
        let _ = row;

        None
    }

    fn is_single(&self, class: &str) -> bool {
        let _ = class;

        false
    }

    fn used_fields(&self, class: &str) -> Vec<(Name, &'static str)> {
        let _ = class;

        vec![]
    }

    fn file(&self, function: FunctionId) -> Option<Name> {
        let _ = function;

        None
    }
}

impl Text {
    pub const fn new(value: &'static str) -> Self {
        Self { value, error: None, risk: None }
    }
}

pub fn fill(template: &str, state: &str, operands: &[&str]) -> String {
    let mut text = String::new();
    let mut rest = template;
    while let Some(position) = rest.find('{') {
        text.push_str(&rest[..position]);
        rest = &rest[position + 1..];
        let place = rest.split_once('}').and_then(|(name, next)| Some((value(name, state, operands)?, next)));
        match place {
            Some((value, next)) => {
                text.push_str(&value);
                rest = next;
            }
            None => text.push('{'),
        }
    }
    text.push_str(rest);

    text
}

fn value(name: &str, state: &str, operands: &[&str]) -> Option<String> {
    match name {
        "s" => Some(state.into()),
        "*" => Some(format!("<<{}>>", operands.join(", "))),
        "+" => Some(operands[1..].join(", ")),
        position => position.parse::<usize>().ok().map(|position| closed(operands[position])),
    }
}

pub(crate) fn closed(text: &str) -> String {
    let mut depth = 0_i32;
    let mut is_quoted = false;
    let mut is_escaped = false;
    for character in text.chars() {
        match character {
            _ if is_escaped => is_escaped = false,
            '\\' if is_quoted => is_escaped = true,
            '"' => is_quoted = !is_quoted,
            _ if is_quoted => {}
            '(' | '[' | '{' | '<' => depth += 1,
            ')' | ']' | '}' | '>' => depth -= 1,
            ' ' if depth == 0 => return format!("({text})"),
            _ => {}
        }
    }

    text.into()
}
