use twa_ir::graph::Constant;

const MEMORY: &[u8] = b"php://memory";
const TEMPORARY: &[u8] = b"php://temp";

pub fn is_memory(path: &Constant) -> bool {
    let Constant::Text(path) = path else { return false };
    let path = path.to_ascii_lowercase();

    path == MEMORY || path.starts_with(TEMPORARY)
}
