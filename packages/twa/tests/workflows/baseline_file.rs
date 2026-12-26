use crate::folder::Folder;

const ORDER: &str = "<?php
#[Temporal\\Workflow\\WorkflowInterface]
class Order {
    #[Temporal\\Workflow\\WorkflowMethod]
    public function run() { return time(); }
}
";

fn folder() -> Folder {
    Folder::with(&[("app.php", ORDER)])
}

fn error_of(baseline: &str) -> String {
    let folder = folder();
    folder.trust(baseline);
    let output = folder.program();
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "");
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn a_baseline_without_a_line_is_an_empty_file() {
    let folder = folder();
    folder.generate();
    assert_eq!(folder.baseline(), "");
}

#[test]
fn a_file_that_is_not_correct_gives_the_line() {
    assert_eq!(
        error_of("trusted = []\n\n[[trusted]]\nfile = \"app.php\"\n"),
        "twa-baseline.toml is not correct at line 3: duplicate key\n"
    );
    assert_eq!(
        error_of("[[trusted]]\nfile = \"app.php\"\nfunction = \"App\\Order::run\"\n"),
        "twa-baseline.toml is not correct at line 3: missing escaped value, expected `b`, `e`, `f`, `n`, `r`, `\\`, `\"`, `x`, `u`, `U`\n"
    );
}

#[test]
fn an_entry_without_a_value_gives_the_line() {
    let entry = "[[trusted]]
file = \"app.php\"
function = \"Order::run\"
line = \"public function run() { return time(); }\"
calls = \"time\"
red = [\"time\"]
";
    assert_eq!(
        error_of(&format!("\n{entry}")),
        "twa-baseline.toml is not correct at line 2: missing field `count`\n"
    );
}
