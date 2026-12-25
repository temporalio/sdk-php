#[path = "build/classes.rs"]
mod classes;
#[path = "build/functions.rs"]
mod functions;
#[path = "build/sdk.rs"]
mod sdk;
#[path = "build/stubs.rs"]
mod stubs;

use mago_prelude::Prelude;
use std::path::PathBuf;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=build");
    let prelude = Prelude::build();

    write("php_functions.txt", sorted(functions::table(&prelude)));
    write("php_classes.txt", sorted(classes::table(&prelude)));
    write("sdk.rs", sdk::table());
}

fn sorted(mut lines: Vec<String>) -> Vec<String> {
    lines.sort();

    lines
}

fn write(name: &str, lines: Vec<String>) {
    let directory = std::env::var_os("OUT_DIR").map(PathBuf::from).unwrap_or_default();

    std::fs::write(directory.join(name), lines.join("\n")).unwrap_or_else(|error| panic!("Unable to write {name}: {error}."));
}
