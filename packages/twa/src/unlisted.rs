use crate::error::{Error, Result};
use crate::parser;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::thread;

const READERS: usize = 4;
const SKIPPED: [&str; 6] = ["vendor", "node_modules", "test", "tests", "stub", "stubs"];
const DECLARATIONS: [&str; 4] = ["class", "interface", "trait", "enum"];

pub(crate) struct Unlisted {
    texts: Vec<(PathBuf, Vec<u8>)>,
    names: HashMap<String, Vec<usize>>,
}

impl Unlisted {
    pub(crate) fn below(directory: &Path, is_autoloaded: impl Fn(&Path) -> bool) -> Self {
        let texts = read(&files(directory, is_autoloaded));
        let mut names: HashMap<String, Vec<usize>> = HashMap::new();
        for (index, (_, _, declared)) in texts.iter().enumerate() {
            declared.iter().for_each(|name| names.entry(name.clone()).or_default().push(index));
        }

        Self { texts: texts.into_iter().map(|(path, text, _)| (path, text)).collect(), names }
    }

    pub(crate) fn texts(&self) -> &[(PathBuf, Vec<u8>)] {
        &self.texts
    }

    pub(crate) fn contains(&self, path: &Path) -> bool {
        self.texts.binary_search_by(|(known, _)| known.as_path().cmp(path)).is_ok()
    }

    pub(crate) fn declaring(&self, class: &str, directory: &Path) -> Result<Option<PathBuf>> {
        let (namespace, name) = class.rsplit_once('\\').unwrap_or(("", class));
        let candidates = self.names.get(&name.to_ascii_lowercase()).into_iter().flatten().map(|index| &self.texts[*index]);
        let found: Vec<_> = candidates
            .filter(|(_, text)| has_namespace(&String::from_utf8_lossy(text), namespace))
            .filter(|(path, text)| {
                parser::parse_text(text.clone(), path, directory)
                    .map_or(true, |(classes, _)| classes.iter().any(|declared| declared.name.eq_ignore_ascii_case(class)))
            })
            .map(|(path, _)| path)
            .collect();
        if found.len() > 1 {
            let files: Vec<_> = found.iter().map(|path| path.strip_prefix(directory).unwrap_or(path).display().to_string()).collect();
            return Err(Error::declared_twice(class, &files));
        }

        Ok(found.first().map(|path| path.to_path_buf()))
    }
}

fn files(directory: &Path, is_autoloaded: impl Fn(&Path) -> bool) -> Vec<PathBuf> {
    let mut files = vec![];
    let mut pending = vec![directory.to_path_buf()];
    while let Some(folder) = pending.pop() {
        for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else { continue };
            if is_autoloaded(&path) {
                continue;
            }
            if kind.is_dir() && !is_skipped(&entry.file_name().to_string_lossy()) && !path.join("composer.json").exists() {
                pending.push(path);
            } else if kind.is_file() && path.extension().is_some_and(|extension| extension == "php") {
                files.push(path);
            }
        }
    }
    files.sort();

    files
}

fn is_skipped(folder: &str) -> bool {
    folder.starts_with('.') || SKIPPED.iter().any(|skipped| skipped.eq_ignore_ascii_case(folder))
}

fn read(paths: &[PathBuf]) -> Vec<(PathBuf, Vec<u8>, Vec<String>)> {
    let read = |path: &PathBuf| {
        let text = std::fs::read(path).ok()?;
        let names = declared_names(&String::from_utf8_lossy(&text));
        Some((path.clone(), text, names))
    };
    thread::scope(|scope| {
        let parts = paths.chunks(paths.len().div_ceil(READERS).max(1));
        let readers: Vec<_> = parts.map(|part| scope.spawn(move || part.iter().filter_map(read).collect::<Vec<_>>())).collect();
        readers.into_iter().flat_map(|reader| reader.join().unwrap()).collect()
    })
}

fn declared_names(text: &str) -> Vec<String> {
    let words = text.split_ascii_whitespace();
    let mut names: Vec<_> = words
        .clone()
        .zip(words.skip(1))
        .filter(|(before, _)| DECLARATIONS.iter().any(|keyword| before.len() >= keyword.len() && before.to_ascii_lowercase().ends_with(keyword)))
        .filter_map(|(_, word)| word.split(|character: char| !character.is_alphanumeric() && character != '_').next())
        .map(str::to_ascii_lowercase)
        .collect();
    names.sort();
    names.dedup();

    names
}

fn has_namespace(text: &str, namespace: &str) -> bool {
    let is_name = |name: &&str| !name.is_empty() && name.chars().all(|character| character.is_alphanumeric() || "_\\".contains(character));
    let is_start = |position: usize| text[..position].chars().next_back().is_none_or(|before| before.is_whitespace() || ";}".contains(before));
    let mut names = text
        .match_indices("namespace")
        .filter(|(position, _)| is_start(*position))
        .filter_map(|(position, keyword)| text[position + keyword.len()..].split([';', '{']).next().map(str::trim))
        .filter(is_name);

    if namespace.is_empty() { names.next().is_none() } else { names.any(|name| name.eq_ignore_ascii_case(namespace)) }
}
