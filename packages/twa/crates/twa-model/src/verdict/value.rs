use serde_json::{Map, Value, json};

const CONSTANT: &str = "$constant";
const NULL: &str = "PhpNull";

pub fn parsed(text: &str) -> Value {
    Reader { rest: text }.value()
}

pub fn at<'v>(function: &'v Value, number: &Value) -> &'v Value {
    let position = number.as_u64().and_then(|number| usize::try_from(number).ok()?.checked_sub(1));

    match position {
        Some(position) if function.is_array() => &function[position],
        _ => &function[number.to_string()],
    }
}

struct Reader<'a> {
    rest: &'a str,
}

impl<'a> Reader<'a> {
    fn accept(&mut self, token: &str) -> bool {
        self.rest = self.rest.trim_start();
        let rest = self.rest.strip_prefix(token);
        self.rest = rest.unwrap_or(self.rest);

        rest.is_some()
    }

    fn word(&mut self) -> &'a str {
        self.rest = self.rest.trim_start();
        let is_part = |character: char| character.is_alphanumeric() || character == '_' || character == '-';
        let end = self.rest.find(|character: char| !is_part(character)).unwrap_or(self.rest.len());
        let (word, rest) = self.rest.split_at(end);
        self.rest = rest;

        word
    }

    fn text(&mut self) -> String {
        let mut text = String::new();
        let mut characters = self.rest.char_indices();
        while let Some((index, character)) = characters.next() {
            match character {
                '"' => {
                    self.rest = &self.rest[index + 1..];
                    break;
                }
                '\\' => text.push(match characters.next() {
                    Some((_, 'n')) => '\n',
                    Some((_, 't')) => '\t',
                    Some((_, 'r')) => '\r',
                    Some((_, 'f')) => '\u{c}',
                    other => other.map_or('\\', |(_, character)| character),
                }),
                character => text.push(character),
            }
        }

        text
    }

    fn value(&mut self) -> Value {
        if self.accept("<<") {
            return Value::Array(self.items(">>"));
        }
        if self.accept("{") {
            return Value::Array(self.items("}"));
        }
        if self.accept("\"") {
            return Value::String(self.text());
        }
        if self.accept("[") {
            return self.record();
        }
        if self.accept("(") {
            return self.function();
        }
        let word = self.word();
        match word {
            "TRUE" => json!(true),
            "FALSE" => json!(false),
            NULL => Value::Null,
            _ => word.parse::<i64>().map_or_else(|_| json!({ CONSTANT: word }), |number| json!(number)),
        }
    }

    fn items(&mut self, end: &str) -> Vec<Value> {
        let mut items = vec![];
        while !self.accept(end) && !self.rest.is_empty() {
            items.push(self.value());
            self.accept(",");
        }

        items
    }

    fn record(&mut self) -> Value {
        let mut fields = Map::new();
        while !self.accept("]") && !self.rest.is_empty() {
            let name = self.word().to_string();
            self.accept("|->");
            fields.insert(name, self.value());
            self.accept(",");
        }

        Value::Object(fields)
    }

    fn function(&mut self) -> Value {
        let mut fields = Map::new();
        while !self.accept(")") && !self.rest.is_empty() {
            let key = self.value();
            self.accept(":>");
            fields.insert(key.as_str().map_or_else(|| key.to_string(), String::from), self.value());
            self.accept("@@");
        }

        Value::Object(fields)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn null_and_an_unknown_value_and_an_uninitialized_field_are_not_the_same() {
        let state = parsed("[rate |-> PhpNull, name |-> Opaque, box |-> Uninitialized]");

        assert_eq!(state["rate"], Value::Null);
        assert_eq!(state["name"], json!({ "$constant": "Opaque" }));
        assert_eq!(state["box"], json!({ "$constant": "Uninitialized" }));
    }
}
