use crate::engines::checked;
use crate::support::project;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::process::Command;
use twa::Classed;

fn output(name: &str) -> PathBuf {
    twa::temp_directory(name).unwrap()
}

fn check(class: &str, options: &Value, directory: &PathBuf) -> (Option<i32>, Value) {
    std::fs::create_dir_all(directory).unwrap();
    let file = directory.join("options.json");
    std::fs::write(&file, options.to_string()).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_twa")).arg("check").arg(project()).arg(class).arg(directory.join("model")).arg(file).output().unwrap();

    (result.status.code(), serde_json::from_slice(&result.stdout).unwrap_or_else(|_| json!(String::from_utf8_lossy(&result.stderr))))
}

fn holds(class: &str, name: &str) -> Value {
    json!({"class": class, "rule": name, "check": name, "passed": true, "verdict": "holds", "message": null, "trace": []})
}

fn standard(class: &str) -> Value {
    json!([
        holds(class, "StandardCanFinish"),
        holds(class, "StandardFinishes"),
        holds(class, "StandardNoOpenOperationAtTheEnd"),
        holds(class, "StandardNoPhpError"),
        holds(class, "StandardHandlersFinishAtTheEnd")
    ])
}

#[test]
fn class_with_the_name_of_a_module_of_the_checker() {
    for name in ["Values", "PhpValues", "Choices", "Server", "WorkflowRuntime", "Sequences"] {
        let directory = output(name);
        let class = format!("App\\Names\\{name}");
        let (code, outcomes) = check(&class, &json!({"standard": true}), &directory);
        let module = directory.join(format!("model/{name}Workflow.tla")).exists();
        std::fs::remove_dir_all(&directory).unwrap();

        assert_eq!((code, outcomes, module), (Some(0), standard(&class), true), "{name}");
    }
}

#[test]
fn class_with_the_name_of_a_check_keeps_the_model_configuration() {
    let directory = output("check");
    let (code, outcomes) = check("App\\Names\\StandardCanFinish", &json!({"standard": true}), &directory);
    let configuration = std::fs::read_to_string(directory.join("model/StandardCanFinishWorkflow.cfg")).unwrap_or_default();
    std::fs::remove_dir_all(&directory).unwrap();

    let header = "SPECIFICATION Spec\nCONSTANTS\n    Null = PhpNull\n    Opaque = Opaque\n    Uninitialized = Uninitialized\n";
    assert_eq!((code, outcomes, configuration.as_str()), (Some(0), standard("App\\Names\\StandardCanFinish"), header));
}

fn greeting() -> Value {
    json!({
        "signals": {"arrivé": [["Zoé"]]},
        "rules": {
            "Greets": {"reachable": {"equals": [{"result": []}, {"value": "Bonjour, Zoé"}]}},
            "NoGuest": {"never": {"equals": [{"property": ["invités"]}, {"value": ["Zoé"]}]}}
        }
    })
}

fn greeted() -> Value {
    json!([
        {"class": "App\\Names\\Café", "rule": "Greets", "check": "Greets", "passed": true, "verdict": "holds", "message": null, "trace": []},
        {
            "class": "App\\Names\\Café", "rule": "NoGuest", "check": "NoGuest", "passed": false, "verdict": "violated", "message": "The rule NoGuest is violated.",
            "values": ["invités = [\"Zoé\"]"],
            "trace": [
                {"status": "running", "events": [{"event": "start"}], "commands": [{"command": "Ack"}]},
                {
                    "status": "completed",
                    "events": [{"event": "signal", "message": {"arrivé": ["Zoé"]}}],
                    "commands": [
                        {"command": "Ack"},
                        {"at": ["workflows/Names/Café.php:23"], "command": "CompleteWorkflow", "id": 1, "result": "Bonjour, Zoé"}
                    ]
                }
            ],
        }
    ])
}

#[test]
fn non_ascii_names_in_the_model_engine() {
    let directory = output("cafe");
    let (code, outcomes) = check("App\\Names\\Café", &greeting(), &directory);
    std::fs::remove_dir_all(&directory).unwrap();

    assert_eq!((code, outcomes), (Some(1), greeted()));
}

#[test]
fn non_ascii_names_in_the_run_engine() {
    let class = "App\\Names\\Café";
    let outcomes = checked(class, &greeting(), "run").unwrap();
    let classed: Vec<_> = outcomes.iter().map(|outcome| Classed { class, outcome }).collect();

    assert_eq!(json!(classed), greeted());
}
