use super::Entry;
use serde::{Deserialize, Serialize};
use std::error::Error;
use std::fs;
use std::path::Path;

pub const FILE: &str = "twa-baseline.toml";

#[derive(Default, Serialize, Deserialize)]
struct Baseline {
    #[serde(default)]
    trusted: Vec<Entry>,
}

pub fn read(folder: &Path) -> Result<Vec<Entry>, Box<dyn Error>> {
    let path = folder.join(FILE);
    if !path.exists() {
        return Ok(vec![]);
    }
    let baseline: Baseline = toml::from_str(&fs::read_to_string(path)?)?;
    Ok(baseline.trusted)
}

pub fn write(folder: &Path, trusted: &[Entry]) -> Result<(), Box<dyn Error>> {
    let trusted = trusted.to_vec();
    let text = toml::to_string_pretty(&Baseline { trusted })?;
    Ok(fs::write(folder.join(FILE), text)?)
}
