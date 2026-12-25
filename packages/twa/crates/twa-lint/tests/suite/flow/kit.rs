use crate::kit::folder;
use twa_php::index::Index;
use twa_temporal::project::open;

const MANIFEST: &str = r#"{"autoload": {"psr-4": {"Greetings\\Flow\\": "src"}}}"#;
const LIST: &str = "vendor/composer/installed.json";
const OWN: &str = r#"{"packages": [{"name": "own/own", "install-path": "../own", "autoload": {"classmap": ["Own.php"]}}]}"#;
const SDK: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../..");

pub fn with_flow(name: &str, flow: &str) -> Index {
    opened(name, &[("src/Flow.php", flow)])
}

pub fn with_package(name: &str, flow: &str, library: &str) -> Index {
    opened(name, &[("src/Flow.php", flow), (LIST, OWN), ("vendor/own/Own.php", library)])
}

pub fn with_installed_sdk(name: &str, flow: &str) -> Index {
    let sdk = format!(r#"{{"packages": [{{"name": "temporal/sdk", "install-path": "{SDK}", "autoload": {{"psr-4": {{"Temporal\\": "src"}}}}}}]}}"#);

    opened(name, &[("src/Flow.php", flow), (LIST, &sdk)])
}

fn opened(name: &str, files: &[(&str, &str)]) -> Index {
    let files = [&[("composer.json", MANIFEST)], files].concat();

    open(&folder(&format!("flow-{name}"), &files)).unwrap_or_else(|error| panic!("{error}"))
}
