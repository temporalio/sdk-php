use std::path::{Path, PathBuf};
use std::time::Instant;
use twa_ir::graph::Instruction;
use twa_php::source::{Compiled, compile};

const STACK_SIZE: usize = 256 * 1024 * 1024;
const LATER_KIND: &str = "of a later parser";
const EXTENSIONS: [&str; 3] = ["phpt", "php", "inc"];

fn sources(path: &Path, found: &mut Vec<PathBuf>) {
    if path.is_symlink() {
        return;
    }
    if path.is_dir() {
        for entry in std::fs::read_dir(path).unwrap() {
            sources(&entry.unwrap().path(), found);
        }
    } else if path.is_file() && path.extension().is_some_and(|extension| EXTENSIONS.iter().any(|known| extension == *known)) {
        found.push(path.into());
    }
}

fn section<'a>(text: &'a [u8], name: &[u8]) -> Option<&'a [u8]> {
    let mut start = 0;
    let mut found = None;
    for line in text.split_inclusive(|byte| *byte == b'\n') {
        let is_title = line.starts_with(b"--") && line.trim_ascii_end().ends_with(b"--");
        match found {
            Some(first) if is_title => return Some(&text[first..start]),
            None if is_title && line.trim_ascii_end() == name => found = Some(start + line.len()),
            _ => {}
        }
        start += line.len();
    }

    found.map(|first| &text[first..])
}

fn has_later_kind(compiled: &Compiled) -> bool {
    let steps = compiled.functions.iter().flat_map(|function| &function.routine.blocks).flat_map(|block| &block.steps);

    steps.into_iter().any(|step| matches!(&step.instruction, Instruction::Unknown { reason, .. } if reason.ends_with(LATER_KIND)))
}

fn check(folder: &Path) {
    let mut paths = vec![];
    sources(folder, &mut paths);
    let texts: Vec<_> = paths.iter().map(|path| std::fs::read(path).unwrap()).collect();
    let start = Instant::now();
    let mut later = vec![];
    let mut count = 0;
    for (path, text) in paths.iter().zip(&texts) {
        let source = section(text, b"--FILE--").unwrap_or(text);
        if let Ok(compiled) = compile(source, &path.to_string_lossy().as_ref().into(), 0) {
            count += 1;
            if has_later_kind(&compiled) {
                later.push(path);
            }
        }
    }
    println!("{}: {} files, {count} with a graph, {} ms", folder.display(), paths.len(), start.elapsed().as_millis());

    assert_ne!(count, 0);
    assert_eq!(later, Vec::<&PathBuf>::new());
}

#[test]
#[ignore = "needs the folders of PHP sources in SOURCES"]
fn each_file_has_a_graph_or_a_reason_without_a_panic() {
    let folders = std::env::var("SOURCES").expect("SOURCES is a list of folders");
    let work = move || folders.split(':').for_each(|folder| check(Path::new(folder)));

    std::thread::Builder::new().stack_size(STACK_SIZE).spawn(work).unwrap().join().unwrap();
}
