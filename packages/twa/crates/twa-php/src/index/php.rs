use super::source::{Origin, Source, Text};
use crate::language::Types;
use twa_ir::graph::{Constant, Float};

type Row = (&'static str, &'static str, &'static str);

const CLASSES: &[Row] = include!(concat!(env!("OUT_DIR"), "/php_classes.rs"));
const EXTENSION_CLASSES: &[Row] = include!(concat!(env!("OUT_DIR"), "/extension_classes.rs"));
const CONSTANTS: &str = include_str!(concat!(env!("OUT_DIR"), "/php_constants.txt"));
const PLACE_OF_FILE: &str = "__COMPILER_HALT_OFFSET__";

pub fn class(key: &str) -> Option<Source> {
    source(CLASSES, key)
}

pub fn extension_class(key: &str) -> Option<Source> {
    source(EXTENSION_CLASSES, key)
}

fn source(rows: &[Row], key: &str) -> Option<Source> {
    let position = rows.binary_search_by_key(&key, |(name, ..)| name).ok()?;
    let (_, path, text) = rows[position];

    Some(Source { path: path.into(), text: Text::Embedded(text), origin: Origin::Library })
}

fn written(name: &str) -> Option<&'static str> {
    if name == PLACE_OF_FILE {
        return None;
    }

    CONSTANTS.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(' '))
}

pub fn constant_types(name: &str) -> Option<Types> {
    written(name).map(|value| match value {
        "int" => Types::INT,
        "bool" => Types::BOOL,
        "float" => Types::FLOAT,
        "text" => Types::TEXT,
        _ => Types::MIXED,
    })
}

pub fn constant(name: &str) -> Option<Constant> {
    let value = written(name)?;

    value.parse().map(Constant::Int).or_else(|_| value.parse().map(|value| Constant::Float(Float(value)))).ok()
}
