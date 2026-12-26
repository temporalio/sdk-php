use crate::sdk::{MODULE, SDK};
use std::fs;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU32, Ordering};
use twa::run::{Answer, run};

static FOLDERS: AtomicU32 = AtomicU32::new(0);

pub struct Folder(PathBuf);

impl Folder {
    pub fn with(files: &[(&str, &str)]) -> Self {
        let number = FOLDERS.fetch_add(1, Ordering::Relaxed);
        let name = format!("twa-go-test-{}-{number}", process::id());
        let folder = Self(std::env::temp_dir().join(name));
        for (name, text) in SDK.iter().chain(&[("go.mod", MODULE)]).chain(files) {
            folder.write(name, text);
        }
        folder
    }

    pub fn write(&self, name: &str, text: &str) {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().expect("a file has a folder")).expect("a new folder");
        fs::write(path, text).expect("a new file");
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn check(&self) -> Answer {
        run(&self.0, false).expect("an answer")
    }

    pub fn error(&self) -> Option<String> {
        run(&self.0, false).err().map(|error| error.to_string())
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn failure(text: &str) -> Answer {
    Answer {
        text: text.to_string(),
        is_success: false,
    }
}

pub fn success(text: &str) -> Answer {
    Answer {
        text: text.to_string(),
        is_success: true,
    }
}
