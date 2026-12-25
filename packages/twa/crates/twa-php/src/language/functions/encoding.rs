use twa_ir::graph::Constant;

const ENCODINGS: [&str; 9] = ["UTF-8", "UTF8", "ASCII", "ISO-8859-1", "ISO-8859-15", "WINDOWS-1251", "WINDOWS-1252", "UTF-16", "8BIT"];

pub fn is_encoding(constant: &Constant) -> bool {
    matches!(constant, Constant::Text(text) if ENCODINGS.iter().any(|encoding| encoding.as_bytes().eq_ignore_ascii_case(text)))
}
