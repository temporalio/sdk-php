use super::super::types::Types;
use std::collections::HashMap;
use std::sync::OnceLock;

const FUNCTIONS: &str = include_str!(concat!(env!("OUT_DIR"), "/function_extensions.txt"));
const CONSTANTS: &str = include_str!(concat!(env!("OUT_DIR"), "/constant_extensions.txt"));

#[derive(Clone, Copy, Debug)]
pub struct Constant {
    pub extension: &'static str,
    pub types: Types,
}

pub fn functions() -> impl Iterator<Item = (&'static str, &'static str)> {
    FUNCTIONS.lines().filter_map(|line| line.split_once('\t'))
}

pub fn constants() -> &'static HashMap<&'static str, Constant> {
    static NAMES: OnceLock<HashMap<&'static str, Constant>> = OnceLock::new();

    NAMES.get_or_init(|| CONSTANTS.lines().filter_map(constant).collect())
}

fn constant(line: &'static str) -> Option<(&'static str, Constant)> {
    let mut columns = line.split('\t');
    let (name, extension) = (columns.next()?, columns.next()?);

    Some((name, Constant { extension, types: Types::named(columns.next()?) }))
}
