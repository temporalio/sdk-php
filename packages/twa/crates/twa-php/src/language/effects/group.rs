use super::class::Class;

pub const FAMILY: char = '*';

pub struct Group {
    pub extensions: &'static [&'static str],
    pub functions: Rows,
    pub constants: Rows,
}

pub struct Rows {
    pub other: Option<Class>,
    pub rows: &'static [(Class, &'static [&'static str])],
}

impl Rows {
    pub fn all(&self) -> impl Iterator<Item = (&'static str, Class)> {
        self.rows.iter().flat_map(|(class, names)| names.iter().map(|name| (*name, *class)))
    }
}
