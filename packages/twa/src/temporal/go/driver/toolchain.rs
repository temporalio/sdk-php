use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::Command;

const NO_GO: &str = "twa needs Go to read a Go project, and the command go does not start";

pub struct Toolchain {
    pub go: PathBuf,
    pub version: String,
    pub cache: PathBuf,
}

impl Toolchain {
    pub fn of(folder: &Path) -> Result<Self, Box<dyn Error + Send + Sync>> {
        let output = Command::new("go")
            .args(["env", "GOROOT", "GOVERSION", "GOCACHE"])
            .current_dir(folder)
            .output()
            .map_err(|error| format!("{NO_GO}: {error}"))?;
        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr).trim().into());
        }
        let text = String::from_utf8(output.stdout)?;
        let [root, version, cache] = text.lines().collect::<Vec<_>>()[..] else {
            return Err(format!("go env gives a text that twa does not know: {text}").into());
        };
        Ok(Self {
            go: Path::new(root).join("bin").join("go"),
            version: version.to_string(),
            cache: PathBuf::from(cache),
        })
    }
}
