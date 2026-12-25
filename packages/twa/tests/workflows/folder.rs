use crate::sdk::SDK;
use std::fs;
use std::path::PathBuf;
use std::process;
use std::sync::atomic::{AtomicU32, Ordering};
use twa::baseline::FILE;
use twa::run::{Answer, run};

const INFECTED: [&str; 2] = ["time", "uniqid"];

static FOLDERS: AtomicU32 = AtomicU32::new(0);

pub struct Folder(PathBuf);

impl Folder {
    pub fn with(files: &[(&str, &str)]) -> Self {
        let number = FOLDERS.fetch_add(1, Ordering::Relaxed);
        let name = format!("twa-test-{}-{number}", process::id());
        let folder = Self(std::env::temp_dir().join(name));
        for (name, text) in files.iter().chain([&SDK]) {
            folder.write(name, text);
        }
        folder
    }

    pub fn write(&self, name: &str, text: &str) {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().expect("a file has a folder")).expect("a new folder");
        fs::write(path, text).expect("a new file");
    }

    pub fn trust(&self, entries: &str) {
        self.write(FILE, entries);
    }

    pub fn baseline(&self) -> String {
        fs::read_to_string(self.0.join(FILE)).expect("a baseline")
    }

    pub fn check(&self) -> Answer {
        self.check_with(&INFECTED)
    }

    pub fn check_with(&self, infected: &[&str]) -> Answer {
        self.run(infected, false)
    }

    pub fn generate(&self) -> Answer {
        self.run(&INFECTED, true)
    }

    fn run(&self, infected: &[&str], generates_a_baseline: bool) -> Answer {
        let names: Vec<_> = infected.iter().map(|name| name.to_string()).collect();
        run(&self.0, &names, generates_a_baseline).expect("an answer")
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
