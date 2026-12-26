use super::toolchain::Toolchain;
use std::error::Error;
use std::fs::{self, File};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;

macro_rules! files {
    ($($name:literal)*) => {
        [$(($name, include_str!(concat!("../../../../drivers/go/", $name)))),*]
    };
}

const FILES: [(&str, &str); 18] = files! {
    "go.mod" "alike.go" "construct.go" "declare.go" "function.go" "interfaces.go" "kind.go" "list.go"
    "list_value.go" "main.go" "name.go" "place.go" "program.go" "store.go" "unit.go" "value.go" "walk.go" "write.go"
};
const PROGRAM: &str = "driver.exe";
const NEW_PROGRAM: &str = "new.exe";

pub fn program(toolchain: &Toolchain) -> Result<PathBuf, Box<dyn Error + Send + Sync>> {
    let mut hash = DefaultHasher::new();
    FILES.hash(&mut hash);
    let name = format!("{}-{:016x}", toolchain.version, hash.finish());
    let folder = toolchain.cache.join("twa").join(name);
    fs::create_dir_all(&folder)?;
    let lock = File::create(folder.join("lock"))?;
    lock.lock()?;
    let program = folder.join(PROGRAM);
    if !program.is_file() {
        build(toolchain, &folder)?;
        fs::rename(folder.join(NEW_PROGRAM), &program)?;
    }
    Ok(program)
}

fn build(toolchain: &Toolchain, folder: &Path) -> Result<(), Box<dyn Error + Send + Sync>> {
    for (name, text) in FILES {
        fs::write(folder.join(name), text)?;
    }
    let output = Command::new(&toolchain.go)
        .args(["build", "-o", NEW_PROGRAM])
        .current_dir(folder)
        .env("CGO_ENABLED", "0")
        .env("GOCACHE", &toolchain.cache)
        .env("GOENV", "off")
        .env("GOTOOLCHAIN", "local")
        .env("GOWORK", "off")
        .env_remove("GOARCH")
        .env_remove("GOFLAGS")
        .env_remove("GOOS")
        .output()?;
    if !output.status.success() {
        let errors = String::from_utf8_lossy(&output.stderr);
        return Err(format!("the driver of Go does not build: {}", errors.trim()).into());
    }
    Ok(())
}
