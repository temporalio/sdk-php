use serde_json::{Map, Value, json};

pub fn parse_value(text: &str) -> Value {
    Parser::parse(text)
}

struct Parser<'a> {
    rest: &'a str,
}

impl<'a> Parser<'a> {
    fn parse(text: &'a str) -> Value {
        Self { rest: text }.value()
    }

    fn accept(&mut self, token: &str) -> bool {
        self.rest = self.rest.trim_start();
        match self.rest.strip_prefix(token) {
            Some(rest) => {
                self.rest = rest;
                true
            }
            None => false,
        }
    }

    fn word(&mut self) -> &'a str {
        self.rest = self.rest.trim_start();
        let end = self.rest.find(|symbol: char| !symbol.is_alphanumeric() && symbol != '_' && symbol != '-').unwrap();
        let (word, rest) = self.rest.split_at(end);
        self.rest = rest;

        word
    }

    fn string(&mut self) -> String {
        let mut result = String::new();
        let mut symbols = self.rest.char_indices();
        while let Some((index, symbol)) = symbols.next() {
            match symbol {
                '"' => {
                    self.rest = &self.rest[index + 1..];
                    return result;
                }
                '\\' => result.push(match symbols.next().unwrap().1 {
                    'n' => '\n',
                    't' => '\t',
                    'r' => '\r',
                    other => other,
                }),
                other => result.push(other),
            }
        }
        panic!("The string has no end");
    }

    fn value(&mut self) -> Value {
        if self.accept("<<") {
            return self.sequence(">>");
        }
        if self.accept("{") {
            return self.sequence("}");
        }
        if self.accept("\"") {
            return Value::String(self.string());
        }
        if self.accept("[") {
            return self.record();
        }
        if self.accept("(") {
            return self.function();
        }
        match self.rest.trim_start().starts_with(|symbol: char| symbol.is_ascii_digit() || symbol == '-') {
            true => json!(self.word().parse::<i64>().unwrap()),
            false => match self.word() {
                "TRUE" => json!(true),
                "FALSE" => json!(false),
                "PhpNull" | "Uninitialized" => Value::Null,
                other => json!({ "constant": other }),
            },
        }
    }

    fn sequence(&mut self, end: &str) -> Value {
        let mut items = vec![];
        while !self.accept(end) {
            items.push(self.value());
            self.accept(",");
        }

        Value::Array(items)
    }

    fn record(&mut self) -> Value {
        let mut fields = Map::new();
        while !self.accept("]") {
            let name = self.word().to_string();
            assert!(self.accept("|->"));
            fields.insert(name, self.value());
            self.accept(",");
        }

        Value::Object(fields)
    }

    fn function(&mut self) -> Value {
        let mut fields = Map::new();
        while !self.accept(")") {
            let key = self.value();
            assert!(self.accept(":>"));
            fields.insert(key.as_str().map_or_else(|| key.to_string(), str::to_string), self.value());
            self.accept("@@");
        }

        Value::Object(fields)
    }
}
