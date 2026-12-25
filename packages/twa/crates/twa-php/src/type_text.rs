use crate::declaration::Type;
use std::fmt;

impl Type {
    pub fn text(&self, class: &dyn Fn(&Self) -> Option<String>) -> String {
        let mut parts = Parts::default();
        parts.add(self, class);
        let is_single = !parts.names.join("|").contains(['|', '&']);
        if parts.has_null && is_single && !parts.names.is_empty() {
            return format!("?{}", parts.names.join("|"));
        }
        if parts.has_null {
            parts.names.push("null".into());
        }

        parts.names.join("|")
    }
}

#[derive(Default)]
struct Parts {
    names: Vec<String>,
    has_null: bool,
}

impl Parts {
    fn add(&mut self, hint: &Type, class: &dyn Fn(&Type) -> Option<String>) {
        let mut members = vec![];
        flatten(hint, &mut members);
        members.sort_by_key(|member| rank(member));
        for member in members {
            match member {
                Type::Null => self.has_null = true,
                Type::Intersection(parts) => {
                    let text = parts.iter().map(|part| part.text(class)).collect::<Vec<_>>().join("&");
                    let is_alone = matches!(hint, Type::Intersection(_));
                    self.names.push(if is_alone { text } else { format!("({text})") });
                }
                member => self.names.push(class(member).unwrap_or_else(|| word(member).into())),
            }
        }
    }
}

fn flatten<'t>(hint: &'t Type, members: &mut Vec<&'t Type>) {
    match hint {
        Type::Nullable(inner) => {
            flatten(inner, members);
            members.push(&Type::Null);
        }
        Type::Union(union) => union.iter().for_each(|member| flatten(member, members)),
        Type::Iterable => members.extend([&Type::Iterable, &Type::Array]),
        hint => members.push(hint),
    }
}

fn rank(member: &Type) -> usize {
    match member {
        Type::Class(_) | Type::Intersection(_) | Type::Scope | Type::Parent | Type::Iterable | Type::Mixed => 0,
        Type::Late => 1,
        Type::Callable => 2,
        Type::Object => 3,
        Type::Array => 4,
        Type::Text => 5,
        Type::Int => 6,
        Type::Float => 7,
        Type::Bool | Type::False | Type::True => 8,
        Type::Void | Type::Never => 9,
        Type::Null | Type::Nullable(_) | Type::Union(_) => 10,
    }
}

fn word(member: &Type) -> &str {
    match member {
        Type::Class(name) => name.split('\0').next().unwrap_or(name),
        Type::Null => "null",
        Type::Bool => "bool",
        Type::True => "true",
        Type::False => "false",
        Type::Int => "int",
        Type::Float => "float",
        Type::Text => "string",
        Type::Array => "array",
        Type::Callable => "callable",
        Type::Iterable => "Traversable",
        Type::Object => "object",
        Type::Mixed => "mixed",
        Type::Void => "void",
        Type::Never => "never",
        Type::Late => "static",
        Type::Scope => "self",
        Type::Parent => "parent",
        Type::Nullable(_) | Type::Union(_) | Type::Intersection(_) => "",
    }
}

impl Type {
    pub fn is_callable(&self) -> bool {
        match self {
            Self::Callable => true,
            Self::Nullable(own) => own.is_callable(),
            _ => false,
        }
    }

    pub fn full_text(&self) -> String {
        self.text(&|member| if let Self::Class(name) = member { Some(name.to_string()) } else { None })
    }

    pub fn of(text: &str) -> Option<Self> {
        if let Some(inner) = text.strip_prefix('?') {
            return Some(Self::Nullable(Box::new(Self::of(inner)?)));
        }
        if text.contains('|') {
            return text.split('|').map(Self::of).collect::<Option<_>>().map(Self::Union);
        }
        let text = text.trim_matches(['(', ')']);
        if text.contains('&') {
            return text.split('&').map(Self::of).collect::<Option<_>>().map(Self::Intersection);
        }

        Some(match text {
            "" => return None,
            "null" => Self::Null,
            "bool" => Self::Bool,
            "true" => Self::True,
            "false" => Self::False,
            "int" => Self::Int,
            "float" => Self::Float,
            "string" => Self::Text,
            "array" => Self::Array,
            "callable" => Self::Callable,
            "object" => Self::Object,
            "mixed" => Self::Mixed,
            "void" => Self::Void,
            "never" => Self::Never,
            "static" => Self::Late,
            "self" => Self::Scope,
            "parent" => Self::Parent,
            name => Self::Class(name.into()),
        })
    }
}

impl fmt::Display for Type {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.text(&|_| None))
    }
}
