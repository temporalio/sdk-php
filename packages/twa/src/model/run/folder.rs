use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{env, fs, io, process};

static FOLDERS: AtomicUsize = AtomicUsize::new(0);

pub struct Folder {
    path: PathBuf,
}

impl Folder {
    pub fn with(files: &[(String, &str)]) -> io::Result<Self> {
        let number = FOLDERS.fetch_add(1, Ordering::Relaxed);
        let name = format!("twa-model-{}-{number}", process::id());
        let folder = Self {
            path: env::temp_dir().join(name),
        };
        fs::create_dir(&folder.path)?;
        for (name, content) in files {
            fs::write(folder.path.join(name), content)?;
        }
        Ok(folder)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}
