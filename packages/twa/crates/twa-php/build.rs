#[path = "build/classes.rs"]
mod classes;
#[path = "build/extensions.rs"]
mod extensions;
#[path = "build/functions.rs"]
mod functions;
#[path = "build/index.rs"]
mod index;
#[path = "build/types.rs"]
mod types;

use mago_prelude::Prelude;
use std::path::PathBuf;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=build");
    let prelude = Prelude::build();

    write("functions.txt", &sorted(functions::functions(&prelude)));
    write("methods.txt", &sorted(functions::methods(&prelude)));
    write("classes.txt", &sorted(classes::classes(&prelude)));
    write("php_classes.rs", &format!("&[\n{}]", index::classes(&prelude, true).concat()));
    write("extension_classes.rs", &format!("&[\n{}]", index::classes(&prelude, false).concat()));
    write("function_extensions.txt", &sorted(extensions::functions(&prelude)));
    write("constant_extensions.txt", &sorted([extensions::constants(&prelude), extensions::class_constants(&prelude)].concat()));
    write("php_constants.txt", &index::constants(&prelude).concat());
}

fn sorted(mut lines: Vec<String>) -> String {
    lines.sort();

    lines.join("\n")
}

fn write(name: &str, text: &str) {
    let directory = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());

    std::fs::write(directory.join(name), text).unwrap_or_else(|error| panic!("Unable to write {name}: {error}."));
}
