use crate::types::{Kind, Type};

pub enum TypeTest {
    Known(bool),
    UnlessNull,
    Integer,
    Shown,
    Unknown,
}

pub fn type_test(name: &str, tested: &Type) -> TypeTest {
    let wanted = match name {
        "is_array" => Kind::Array,
        "is_string" => Kind::String,
        "is_int" => Kind::Int,
        _ => Kind::Bool,
    };
    let is_wanted = tested.kind == wanted || tested.class.as_deref() == Some(wanted.to_string().as_str());
    match tested.kind {
        Kind::Opaque if !matches!(tested.class.as_deref(), Some("array" | "string" | "int" | "bool")) => TypeTest::Unknown,
        Kind::Opaque if is_wanted && tested.nullable => TypeTest::Unknown,
        Kind::Mixed if tested.class.is_none() => TypeTest::Shown,
        Kind::Mixed | Kind::Never | Kind::Closure => TypeTest::Unknown,
        _ if !is_wanted => TypeTest::Known(false),
        _ if tested.nullable => TypeTest::UnlessNull,
        Kind::Int => TypeTest::Integer,
        _ => TypeTest::Known(true),
    }
}
