use super::super::class::{Class::NotKnown, ENVIRONMENT, PURE, SETTING};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["ctype", "json", "pcre", "tokenizer"],
    functions: Rows { other: Some(PURE), rows: &[(NotKnown("the class of the object decides"), &["jsonserializable::jsonserialize"])] },
    constants: Rows { other: Some(PURE), rows: &[(ENVIRONMENT, &["PCRE_*"]), (SETTING, &["T_*"])] },
};
