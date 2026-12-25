pub enum Form {
    To(&'static str),
    Last(&'static str),
    Each(&'static Form),
    Members(&'static Form),
    Value,
    Named(&'static str),
    Fields(&'static [Field]),
    By(&'static str, &'static [Case]),
    Exact(&'static [Field], &'static Form),
    Tagged(&'static Tags),
}

pub struct Field {
    pub name: &'static str,
    pub form: Form,
    pub is_optional: bool,
}

pub struct Case {
    pub values: &'static [&'static str],
    pub fields: &'static [Field],
}

pub struct Tags {
    pub cases: &'static [(&'static str, &'static [Field])],
    pub item: &'static Form,
}

pub const fn field(name: &'static str, form: Form) -> Field {
    Field { name, form, is_optional: false }
}

pub const fn optional(name: &'static str, form: Form) -> Field {
    Field { name, form, is_optional: true }
}

pub const fn case(values: &'static [&'static str], fields: &'static [Field]) -> Case {
    Case { values, fields }
}

impl Case {
    pub fn holds(&self, tag: &str) -> String {
        match self.values {
            [value] => format!("{tag} = \"{value}\""),
            values => format!("{tag} \\in {{{}}}", values.iter().map(|value| format!("\"{value}\"")).collect::<Vec<_>>().join(", ")),
        }
    }
}
