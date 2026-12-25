use super::form::{Field, Form};

pub struct Layer {
    pub sorts: &'static [&'static str],
    pub tables: &'static [Table],
    pub forms: &'static [(&'static str, Form)],
    pub fields: &'static [Field],
    pub roots: &'static [(&'static str, &'static str)],
    pub beside: &'static [Beside],
    pub settled: Option<&'static str>,
}

pub struct Table {
    pub sort: &'static str,
    pub column: Field,
    pub is_sequence: bool,
}

pub struct Beside {
    pub of: &'static str,
    pub sort: &'static str,
    pub operator: &'static str,
}
