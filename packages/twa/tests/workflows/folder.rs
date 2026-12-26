use crate::sdk::SDK;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{self, Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};
use twa::baseline::FILE;
use twa::kind::{Infection, Kind};
use twa::program::Program;
use twa::run::{Answer, check, run};
use twa::temporal::{program_of, project};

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

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn trust(&self, entries: &str) {
        self.write(FILE, entries);
    }

    pub fn baseline(&self) -> String {
        fs::read_to_string(self.0.join(FILE)).expect("a baseline")
    }

    pub fn check(&self) -> Answer {
        run(&self.0, false).expect("an answer")
    }

    pub fn check_with(&self, infected: &str) -> Answer {
        let (project, texts) = project(&self.0).expect("Mago reads the project");
        let function = project.find(infected).expect("a function");
        let rows = project.rows_of(function).into_iter();
        let infection = Infection::of_a_call(Kind::Time);
        let program = Program {
            infected: rows.map(|row| (row, infection)).collect(),
            ..program_of(project, texts)
        };
        check(&self.0, &program, false).expect("an answer")
    }

    pub fn program(&self) -> Output {
        let mut program = Command::new(env!("CARGO_BIN_EXE_twa"));
        program.arg(&self.0).output().expect("the program runs")
    }

    pub fn generate(&self) -> Answer {
        run(&self.0, true).expect("an answer")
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
