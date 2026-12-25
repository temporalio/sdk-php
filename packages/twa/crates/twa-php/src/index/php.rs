use super::source::{Origin, Source, Text};
use crate::language::{constant_read, constants};
use twa_ir::effect::Read;
use twa_ir::graph::{Constant, Float};
use twa_ir::value::Content;

type Row = (&'static str, &'static str, &'static str);

const CLASSES: &[Row] = include!(concat!(env!("OUT_DIR"), "/php_classes.rs"));
const EXTENSION_CLASSES: &[Row] = include!(concat!(env!("OUT_DIR"), "/extension_classes.rs"));
const CONSTANTS: &str = include_str!(concat!(env!("OUT_DIR"), "/php_constants.txt"));
const PLACE_OF_FILE: &str = "__COMPILER_HALT_OFFSET__";
const BYTES_OF_AN_INT: &str = "PHP_INT_SIZE";

pub fn class(key: &str) -> Option<Source> {
    source(CLASSES, key)
}

pub fn extension_class(key: &str) -> Option<Source> {
    source(EXTENSION_CLASSES, key)
}

fn source(rows: &[Row], key: &str) -> Option<Source> {
    let position = rows.binary_search_by_key(&key, |(name, ..)| name).ok()?;
    let (_, path, text) = rows[position];

    Some(Source { path: path.into(), text: Text::Embedded(text), origin: Origin::Php })
}

fn written(name: &str) -> Option<&'static str> {
    if name == PLACE_OF_FILE {
        return None;
    }

    CONSTANTS.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(' '))
}

pub fn is_always_present(name: &str) -> bool {
    written(name).is_some()
}

pub fn is_of_machine(name: &str) -> bool {
    constant_read(name) == Some(Read::Environment)
}

pub fn constant(name: &str) -> Option<Constant> {
    let value = written(name).filter(|_| name == BYTES_OF_AN_INT || !is_of_machine(name))?;

    value.parse().map(Constant::Int).or_else(|_| value.parse().map(|value| Constant::Float(Float(value)))).ok()
}

pub fn constant_content(name: &str) -> Option<Content> {
    constants().get(name).filter(|_| name != PLACE_OF_FILE).map(|constant| constant.types.content())
}
