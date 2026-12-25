use std::fs;
use std::path::{Path, PathBuf};

const MANIFEST: &str = r#"{"autoload": {"psr-4": {"Rev\\": "src"}}}"#;
const SIMPLE: &str = "<?php\n\nnamespace Rev;\n\nuse Temporal\\Workflow\\WorkflowInterface;\nuse Temporal\\Workflow\\WorkflowMethod;\n\n#[WorkflowInterface]\nfinal class Simple\n{\n    #[WorkflowMethod]\n    public function run()\n    {\n        return 1;\n    }\n}\n";

pub fn folder(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    for (path, text) in files {
        let path = folder.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    folder
}

pub fn mapped(name: &str, files: &[(&str, &str)]) -> PathBuf {
    folder(&format!("mapped-{name}"), &[&[("composer.json", MANIFEST)], files].concat())
}

pub fn unlisted(name: &str, files: &[(&str, &str)]) -> PathBuf {
    folder(&format!("unlisted-{name}"), &[&[("composer.json", "{}")], files].concat())
}

pub fn workflow(class: &str, value: &str) -> String {
    SIMPLE.replace("class Simple", &format!("class {class}")).replace("return 1;", &format!("return {value};"))
}
