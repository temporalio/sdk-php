use twa_ir::graph::Constant;

const MEMORY: &[u8] = b"php://memory";
const TEMPORARY: &[u8] = b"php://temp";

pub fn is_memory(path: &Constant) -> bool {
    let Constant::Text(path) = path else { return false };

    path.eq_ignore_ascii_case(MEMORY) || is_temporary(path)
}

pub fn is_temporary(start: &[u8]) -> bool {
    start.to_ascii_lowercase().starts_with(TEMPORARY)
}
