use std::path::Path;
use std::process::{Command, Stdio};

const SETTINGS: [&str; 13] = [
    "output_buffering=Off",
    "error_reporting=32767",
    "display_errors=1",
    "display_startup_errors=1",
    "log_errors=0",
    "html_errors=0",
    "docref_ext=.html",
    "precision=14",
    "serialize_precision=-1",
    "memory_limit=128M",
    "zend.assertions=1",
    "zend.exception_ignore_args=0",
    "short_open_tag=0",
];

pub fn printed(program: &str, test: &Path, code: &[u8]) -> Vec<u8> {
    let file = test.with_extension("php");
    std::fs::write(&file, code).unwrap();
    let mut command = Command::new(program);
    command.arg("-n").args(SETTINGS.iter().flat_map(|setting| ["-d", setting])).arg("-f").arg(&file);
    let output = command.stdin(Stdio::null()).output().unwrap();
    std::fs::remove_file(&file).unwrap();

    [output.stdout, output.stderr].concat()
}
