use std::io;
use std::path::Path;

pub(crate) const VALUES: &str = include_str!("../runtime/Values.tla");
pub(crate) const PHP_VALUES: &str = include_str!("../runtime/PhpValues.tla");
pub(crate) const FILES: [(&str, &str); 5] = [
    ("Values.tla", VALUES),
    ("PhpValues.tla", PHP_VALUES),
    ("Choices.tla", include_str!("../runtime/Choices.tla")),
    ("Server.tla", include_str!("../runtime/Server.tla")),
    ("WorkflowRuntime.tla", include_str!("../runtime/WorkflowRuntime.tla")),
];

pub(crate) fn save(directory: &Path) -> io::Result<()> {
    FILES.iter().try_for_each(|(file, text)| std::fs::write(directory.join(file), text))
}
