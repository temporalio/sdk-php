use super::CHECK_SECONDS;
use std::path::Path;
use twa::{ModelOptions, read_file};

pub(super) fn read(options: Option<&String>) -> Result<ModelOptions, Box<dyn std::error::Error>> {
    Ok(match options {
        Some(path) => ModelOptions::from_json(&read_file(Path::new(path))?)?,
        None => ModelOptions::default(),
    })
}

pub(super) fn limited(mut options: ModelOptions) -> ModelOptions {
    options.seconds.get_or_insert(CHECK_SECONDS);
    options
}
