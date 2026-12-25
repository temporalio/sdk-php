use crate::export::MODULE;
use crate::reduction::FILES;
use std::fs;
use std::io::Result;
use std::path::Path;

const RUNTIME: [(&str, &str); 9] = [
    ("Values.tla", include_str!("../runtime/Values.tla")),
    ("PhpValues.tla", include_str!("../runtime/PhpValues.tla")),
    ("LanguageValues.tla", include_str!("../../twa-php/tla/LanguageValues.tla")),
    ("Choices.tla", include_str!("../runtime/Choices.tla")),
    ("Server.tla", include_str!("../runtime/Server.tla")),
    ("WorkflowRuntime.tla", include_str!("../runtime/WorkflowRuntime.tla")),
    ("Sdk.tla", include_str!("../runtime/Sdk.tla")),
    ("Objects.tla", include_str!("../runtime/Objects.tla")),
    ("Graph.tla", MODULE),
];

pub fn write(folder: &Path, model: &str, reduction: &str) -> Result<()> {
    fs::create_dir_all(folder)?;
    for (name, text) in RUNTIME.into_iter().chain(FILES).chain([("Model.tla", model), ("Reduction.tla", reduction)]) {
        fs::write(folder.join(name), text)?;
    }

    Ok(())
}
