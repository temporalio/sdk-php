use crate::error::{Error, Result};
use serde_json::Value;
use std::path::Path;

const OFFICIAL_SDK: &str = "github.com/temporalio/sdk-php";

pub fn accept_locked_sdk(directory: &Path) -> Result<()> {
    let Ok(lock) = std::fs::read(directory.join("composer.lock")) else { return Ok(()) };
    let lock: Value = serde_json::from_slice(&lock).unwrap_or_default();
    let sdk = lock["packages"].as_array().into_iter().flatten().find(|package| package["name"] == "temporal/sdk");
    match sdk.and_then(|sdk| sdk["source"]["url"].as_str()) {
        Some(url) if !url.to_ascii_lowercase().contains(OFFICIAL_SDK) => Err(Error::Project(format!(
            "The project has no Temporal PHP SDK in vendor, and composer.lock takes temporal/sdk from {url}. The tool contains only the official temporal/sdk. Run composer install."
        ))),
        _ => Ok(()),
    }
}
