mod build;
mod toolchain;

use super::borders::VARIABLES;
use crate::ir::{Ir, read};
use build::program;
use std::error::Error;
use std::io::{BufReader, read_to_string};
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use toolchain::Toolchain;

pub fn ir(folder: &Path) -> Result<Ir, Box<dyn Error + Send + Sync>> {
    let mut driver = Command::new(program(&Toolchain::of(folder)?)?)
        .args(VARIABLES)
        .current_dir(folder)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let (Some(output), Some(errors)) = (driver.stdout.take(), driver.stderr.take()) else {
        return Err("the driver of Go has no output".into());
    };
    let errors = thread::spawn(move || read_to_string(errors));
    let ir = read(BufReader::new(output));
    let errors = errors.join().unwrap_or_else(|_| Ok(String::new()))?;
    let status = driver.wait()?;
    if status.success() {
        return ir;
    }
    if !errors.trim().is_empty() {
        return Err(errors.trim().into());
    }
    ir.and_then(|_| Err(format!("the driver of Go ends with {status}").into()))
}
