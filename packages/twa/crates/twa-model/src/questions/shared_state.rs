use super::{Asked, Found, Globals, effects};
use twa_ir::effect::Read;
use twa_ir::questions::touched;

pub fn found(asked: &Asked, globals: Globals<'_>) -> Vec<Found> {
    let mut found = vec![];
    for touched in touched(&asked.bound) {
        let Some((construct, _)) = globals(&touched.name) else { continue };
        if touched.is_changed {
            found.extend(effects::of(touched.context, touched.line, construct, Read::SharedState));
        }
    }

    found
}
