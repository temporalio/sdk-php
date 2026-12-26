use super::Entry;
use serde::{Deserialize, Serialize};
use std::error::Error;
use std::fs;
use std::path::Path;

pub const FILE: &str = "twa-baseline.toml";

#[derive(Default, Serialize, Deserialize)]
struct Baseline {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    trusted: Vec<Entry>,
}

pub fn read(folder: &Path) -> Result<Vec<Entry>, Box<dyn Error + Send + Sync>> {
    let path = folder.join(FILE);
    if !path.exists() {
        return Ok(vec![]);
    }
    let text = fs::read_to_string(path)?;
    let baseline: Baseline = toml::from_str(&text).map_err(|error| not_correct(&text, &error))?;
    Ok(baseline.trusted)
}

fn not_correct(text: &str, error: &toml::de::Error) -> String {
    let start = error.span().map_or(0, |span| span.start);
    let line = text
        .bytes()
        .take(start)
        .filter(|byte| *byte == b'\n')
        .count()
        + 1;
    let reason = error.message();
    format!("{FILE} is not correct at line {line}: {reason}")
}

pub fn write(folder: &Path, trusted: &[Entry]) -> Result<(), Box<dyn Error + Send + Sync>> {
    let trusted = trusted.to_vec();
    let text = toml::to_string_pretty(&Baseline { trusted })?;
    Ok(fs::write(folder.join(FILE), text)?)
}
