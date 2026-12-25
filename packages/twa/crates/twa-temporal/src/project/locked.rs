use serde_json::Value;
use std::path::Path;

const OFFICIAL_SDK: &str = "github.com/temporalio/sdk-php";

pub fn refused(directory: &Path) -> Option<String> {
    let lock: Value = serde_json::from_slice(&std::fs::read(directory.join("composer.lock")).ok()?).ok()?;
    let sdk = lock["packages"].as_array()?.iter().find(|package| package["name"] == "temporal/sdk")?;
    let url = sdk["source"]["url"].as_str()?;

    (!url.to_ascii_lowercase().contains(OFFICIAL_SDK)).then(|| {
        format!("The project has no Temporal PHP SDK in vendor, and composer.lock takes temporal/sdk from {url}. The tool contains only the official temporal/sdk. Run composer install.")
    })
}
