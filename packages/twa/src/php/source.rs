use super::development::{INSTALLED, PROJECT};
use mago_database::file::{File, FileType};
use std::borrow::Cow;
use std::fs;
use std::io;
use std::path::Path;

const PACKAGES: &str = "vendor/";

pub struct Source {
    pub name: String,
    pub text: Vec<u8>,
}

impl Source {
    pub fn is_of_a_package(&self) -> bool {
        self.name.starts_with(PACKAGES)
    }

    pub fn into_file(self) -> File {
        let kind = if self.is_of_a_package() {
            FileType::Vendored
        } else {
            FileType::Host
        };
        File::new(
            Cow::Owned(self.name.into_bytes()),
            kind,
            None,
            Cow::Owned(self.text),
        )
    }
}

pub fn sources(root: &Path) -> io::Result<Vec<Source>> {
    let mut sources = vec![];
    collect(root, "", &mut sources)?;
    Ok(sources)
}

fn collect(folder: &Path, prefix: &str, sources: &mut Vec<Source>) -> io::Result<()> {
    let mut entries = fs::read_dir(folder)?.collect::<io::Result<Vec<_>>>()?;
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let name = format!("{prefix}{}", entry.file_name().to_string_lossy());
        let kind = entry.file_type()?;
        if kind.is_dir() {
            collect(&entry.path(), &format!("{name}/"), sources)?;
        } else if kind.is_file() && is_read(&name) {
            sources.push(Source {
                name,
                text: fs::read(entry.path())?,
            });
        }
    }
    Ok(())
}

fn is_read(name: &str) -> bool {
    let is_code = name.ends_with(".php") && !name.ends_with(".blade.php");
    is_code || is_of_composer(name)
}

pub fn is_of_composer(name: &str) -> bool {
    [PROJECT, INSTALLED].contains(&name)
}
