use std::fs;
use std::path::{Path, PathBuf};
use twa_php::index::Index;
use twa_temporal::project::open;

const FLOW: &str = include_str!("../php/Flow.php");
const SDK: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../..");
const INTERVAL: &str =
    "<?php namespace Carbon; class CarbonInterval extends \\DateInterval { static function __callStatic(string $method, array $parameters) {} }";
const GREETINGS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/php");

pub fn folder(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    for (path, text) in files {
        let path = folder.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    folder
}

pub fn index(name: &str, files: &[(&str, &str)]) -> Index {
    open(&folder(name, files)).unwrap_or_else(|error| panic!("{error}"))
}

pub fn with_body(name: &str, body: &str) -> Index {
    let manifest = format!(r#"{{"autoload": {{"psr-4": {{"Greetings\\Flow\\": "src", "Greetings\\": "{GREETINGS}"}}}}}}"#);

    let packages = format!(
        r#"{{"packages": [
{{"name": "temporal/sdk", "install-path": "{SDK}", "autoload": {{"psr-4": {{"Temporal\\": "src"}}}}}},
{{"name": "nesbot/carbon", "install-path": "../nesbot/carbon", "autoload": {{"classmap": ["interval.php"]}}}}
]}}"#
    );
    let files = [
        ("composer.json", &*manifest),
        ("src/Flow.php", &*FLOW.replacen("BODY;", body, 1)),
        ("vendor/composer/installed.json", &packages),
        ("vendor/nesbot/carbon/interval.php", INTERVAL),
    ];

    index(&format!("flow-{name}"), &files)
}
