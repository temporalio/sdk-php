use super::record::{Header, Ir, Record};
use serde::Deserialize;
use std::error::Error;
use std::fmt::Display;
use std::io::BufRead;

const VERSION: u32 = 1;

pub fn read(text: impl BufRead) -> Result<Ir, Box<dyn Error + Send + Sync>> {
    let mut lines = (1..).zip(text.lines());
    let Some((line, header)) = lines.next() else {
        return Err("the IR is empty".into());
    };
    let header: Header = parsed(line, &header?)?;
    if header.ir != VERSION {
        let error = format!("the version is {}, and twa reads {VERSION}", header.ir);
        return Err(wrong(line, error));
    }
    let mut ir = Ir::default();
    let mut last = None;
    for (line, text) in lines {
        let record: Record = parsed(line, &text?)?;
        let named = record.last_function().map(|function| (function, line));
        if named.map(|it| it.0) > last.map(|it: (u32, usize)| it.0) {
            last = named;
        }
        ir.add(record);
    }
    match last {
        Some((function, line)) if function as usize >= ir.functions.len() => {
            Err(wrong(line, format!("there is no function {function}")))
        }
        _ => Ok(ir),
    }
}

impl Ir {
    fn add(&mut self, record: Record) {
        match record {
            Record::Function(function) => self.functions.push(function),
            Record::Call(call) => self.calls.push(call),
            Record::Stored(stored) => self.stored.push(stored),
            Record::Error(error) => self.errors.push(error),
        }
    }
}

fn parsed<'t, T: Deserialize<'t>>(
    line: usize,
    text: &'t str,
) -> Result<T, Box<dyn Error + Send + Sync>> {
    serde_json::from_str(text).map_err(|error| wrong(line, error))
}

fn wrong(line: usize, error: impl Display) -> Box<dyn Error + Send + Sync> {
    format!("line {line} of the IR: {error}").into()
}
