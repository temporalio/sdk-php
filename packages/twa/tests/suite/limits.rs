use crate::support::{bounded, project};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use twa::{Model, ModelOptions, Project};

const NESTED: &str = "The code is nested deeper than 500 levels in Chain.php:15. Write a variable or a method for a part of the code in its place, because the tool reads that construct.\n";
const NOTHING_CHECKED: &str = "The audit checked no class, because the tool refused each workflow class. Read the error of each class in the report.\n";
const CPU_SECONDS: u32 = 10;
const WALL_BACKSTOP: Duration = Duration::from_secs(600);

fn chain(name: &str, members: &str, body: &str) -> PathBuf {
    let project = PathBuf::from("target/limits").join(name);
    std::fs::create_dir_all(project.join("src")).unwrap();
    std::fs::write(project.join("composer.json"), r#"{"autoload": {"psr-4": {"Limits\\": "src"}}}"#).unwrap();
    let source = format!(
        r#"<?php

namespace Limits;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Chain
{{
{members}
    #[WorkflowMethod]
    public function run()
    {{
        {body}
    }}
}}
"#
    );
    std::fs::write(project.join("src/Chain.php"), source).unwrap();
    project
}

fn run(arguments: &[&str]) -> (Option<i32>, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_twa")).args(arguments).output().unwrap();
    (output.status.code(), String::from_utf8(output.stderr).unwrap())
}

fn cpu_limited() -> Command {
    let mut command = Command::new("/bin/sh");
    command.arg("-c").arg(format!("ulimit -t {CPU_SECONDS} && exec \"$0\" \"$@\"")).arg(env!("CARGO_BIN_EXE_twa"));
    command
}

fn converted_in_ten_seconds(project: &Path) -> Option<Option<i32>> {
    let mut snapshot = cpu_limited();
    snapshot.arg("snapshot").arg(project).arg("Limits\\Chain").arg(project.join("snapshot.json"));
    bounded(&mut snapshot, WALL_BACKSTOP).map(|output| output.status.code())
}

#[test]
fn long_expression_is_refused_in_check_and_lint() {
    let mut results = vec![];
    for terms in [5000, 100000] {
        let project = chain(&format!("concatenation-{terms}"), "", &format!("return 'a'{};", " . 'a'".repeat(terms - 1)));
        let project = project.to_str().unwrap();
        results.push(run(&["check", project, "Limits\\Chain", &format!("{project}/output")]));
        results.push(run(&["lint", project, "Limits\\Chain"]));
    }

    assert_eq!(results, vec![(Some(2), NESTED.to_string()); 4]);
}

#[test]
fn closures_just_below_the_limit_are_checked_in_an_audit_thread() {
    let audit = |depth: usize| {
        let project = chain(&format!("closures-{depth}"), "", &format!("$f = {}1; return 1;", "fn () => ".repeat(depth)));
        let output = Command::new(env!("CARGO_BIN_EXE_twa")).arg("audit").arg(&project).arg(project.join("output")).output().unwrap();
        let report: Value = serde_json::from_slice(&output.stdout).unwrap();
        (output.status.code(), report["summary"]["checked"].clone(), report["classes"][0]["error"].clone(), String::from_utf8(output.stderr).unwrap())
    };

    assert_eq!(
        [audit(241), audit(242)],
        [(Some(0), Value::from(1), Value::Null, String::new()), (Some(2), Value::from(0), Value::from(NESTED.trim_end()), NOTHING_CHECKED.to_string())]
    );
}

#[test]
fn forty_nested_calls_convert_in_ten_seconds() {
    let project = chain("calls", "", &format!("return {}1{};", "max(1, ".repeat(40), ")".repeat(40)));

    assert_eq!(converted_in_ten_seconds(&project), Some(Some(0)));
}

#[test]
fn three_thousand_timers_convert_in_ten_seconds() {
    let project = chain("timers", "", &"yield \\Temporal\\Workflow::timer(1);\n        ".repeat(3000));

    assert_eq!(converted_in_ten_seconds(&project), Some(Some(0)));
}

#[test]
fn ten_thousand_properties_convert_in_ten_seconds() {
    let members: String = (0..10000).map(|index| format!("    public int $value{index} = 0;\n")).collect();
    let project = chain("properties", &members, "return 1;");

    assert_eq!(converted_in_ten_seconds(&project), Some(Some(0)));
}

#[test]
fn flat_match_with_ten_thousand_arms_converts_in_ten_seconds() {
    let arms: String = (0..10000).map(|index| format!("{index} => {index}, ")).collect();
    let project = chain("match", "", &format!("return match (1) {{ {arms}default => 0 }};"));

    assert_eq!(converted_in_ten_seconds(&project), Some(Some(0)));
}

#[test]
fn fifty_thousand_signal_handlers_convert_in_ten_seconds() {
    let members: String =
        (0..51200).map(|index| format!("    #[\\Temporal\\Workflow\\SignalMethod]\n    public function receive{index}(): void\n    {{\n    }}\n")).collect();
    let project = chain("signals", &members, "return 1;");

    assert_eq!(converted_in_ten_seconds(&project), Some(Some(0)));
}

#[test]
fn ninety_six_thousand_signal_handlers_lint_in_ten_seconds() {
    let members: String =
        (0..96000).map(|index| format!("    #[\\Temporal\\Workflow\\SignalMethod]\n    public function receive{index}(): void\n    {{\n    }}\n")).collect();
    let project = chain("lint-signals", &members, "return 1;");
    let mut lint = cpu_limited();
    lint.arg("lint").arg(&project).arg("Limits\\Chain");

    assert_eq!(bounded(&mut lint, WALL_BACKSTOP).map(|output| output.status.code()), Some(Some(0)));
}

#[test]
fn thirty_sequential_ifs_of_a_pure_method_give_the_value_of_php() {
    let ifs = "        if ($x > $y) { $y = $y + 3; } else { $x = $x + 2; }\n".repeat(30);
    let check = format!("    public function check()\n    {{\n        $x = 1;\n        $y = 0;\n{ifs}        return $x * 1000 + $y;\n    }}\n");
    let project = chain("ifs", &check, "if ($this->check() !== 37036) { yield \\Temporal\\Workflow::await(fn () => false); } return 1;");
    let mut audit = Command::new(env!("CARGO_BIN_EXE_twa"));
    audit.arg("audit").arg(&project).arg(project.join("output"));
    let verdicts = bounded(&mut audit, Duration::from_secs(120)).map(|output| {
        let report: Value = serde_json::from_slice(&output.stdout).unwrap();
        let outcomes = report["classes"][0]["outcomes"].as_array().cloned().unwrap_or_default();
        (output.status.code(), outcomes.iter().map(|outcome| outcome["verdict"].clone()).collect::<Vec<_>>())
    });

    assert_eq!(verdicts, Some((Some(0), vec![Value::from("holds"); 5])));
}

#[test]
fn largest_batch_size_gives_the_outcomes_of_a_batch_of_all_events() {
    let check = |size: u32| {
        let options = PathBuf::from("target/limits").join(format!("batch-{size}.json"));
        std::fs::create_dir_all("target/limits").unwrap();
        let settings = serde_json::json!({
            "engine": "run", "standard": true, "arguments": ["bank", 2],
            "signals": { "withdraw": [["A", "ref-1", 10], ["B", "ref-2", 5]] }, "maxMessages": 2, "batchSize": size
        });
        std::fs::write(&options, settings.to_string()).unwrap();
        let mut check = Command::new(env!("CARGO_BIN_EXE_twa"));
        check.arg("check").arg(project()).arg("App\\MoneyBatchWorkflow").arg(format!("target/limits/batch-{size}")).arg(&options);
        bounded(&mut check, Duration::from_secs(120)).map(|output| (output.status.code(), String::from_utf8(output.stdout).unwrap()))
    };
    let all_events = check(8);

    assert_eq!((check(2147483647), all_events.is_some()), (all_events, true));
}

fn range_refusal(name: &str) -> Option<String> {
    Model::convert(&Project::open(&project()).unwrap(), &format!("App\\Limits\\{name}"), &ModelOptions::default()).err().map(|error| error.to_string())
}

fn outside_the_range(file: &str, line: u32) -> Option<String> {
    Some(format!(
        "The value of the expression is outside the integer range of the model, from -2147483647 to 2147483647 in {file}:{line}. To check this code, give the option \"engine\": \"run\"."
    ))
}

#[test]
fn intervals_outside_the_range_of_the_model_are_refused() {
    let names = [
        "TimerRangeWorkflow",
        "TextTimerRangeWorkflow",
        "CarbonTimerRangeWorkflow",
        "TimeoutRangeWorkflow",
        "LongTimerWorkflow",
        "NegativeTimerWorkflow",
        "DayTimerWorkflow",
    ];

    assert_eq!(names.map(range_refusal), names.map(|name| outside_the_range(&format!("{name}.php"), 17)));
}

#[test]
fn version_bound_outside_the_range_of_the_model_is_refused() {
    assert_eq!(range_refusal("VersionRangeWorkflow"), outside_the_range("VersionRangeWorkflow.php", 17));
}

#[test]
fn inverted_version_bounds_are_refused_in_check_and_audit() {
    let project = |minimum: i32, maximum: i32| {
        chain(&format!("version-{minimum}-{maximum}"), "", &format!("return \\Temporal\\Workflow::getVersion('change', {minimum}, {maximum});"))
    };
    let check = |minimum, maximum| {
        Model::convert(&Project::open(&project(minimum, maximum)).unwrap(), "Limits\\Chain", &ModelOptions::default()).err().map(|error| error.to_string())
    };
    let inverted = |minimum, maximum| {
        format!(
            "The minimum version {minimum} of getVersion() is larger than the maximum version {maximum} in Chain.php:15. The Go SDK of RoadRunner fails each workflow task at this call. Give a minimum version that is not larger than the maximum version."
        )
    };
    let audited = project(5, 1);
    let output = Command::new(env!("CARGO_BIN_EXE_twa")).arg("audit").arg(&audited).arg(audited.join("audited")).output().unwrap();
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();

    assert_eq!(
        (
            [(1, 0), (5, 1), (2, -1), (0, -1), (-2, -3), (1, 1), (-1, 2)].map(|(minimum, maximum)| check(minimum, maximum)),
            (output.status.code(), report["classes"][0]["error"].clone(), String::from_utf8(output.stderr).unwrap())
        ),
        (
            [Some(inverted(1, 0)), Some(inverted(5, 1)), Some(inverted(2, -1)), Some(inverted(0, -1)), Some(inverted(-2, -3)), None, None],
            (Some(2), Value::from(inverted(5, 1)), NOTHING_CHECKED.to_string())
        )
    );
}

#[test]
fn retry_limit_outside_the_range_of_the_model_is_refused() {
    assert_eq!(range_refusal("AttemptsRangeWorkflow"), outside_the_range("AttemptsRangeWorkflow.php", 26));
}

#[test]
fn text_key_outside_the_range_of_the_model_is_refused() {
    assert_eq!(range_refusal("KeyRangeWorkflow"), outside_the_range("KeyRangeWorkflow.php", 17));
}

#[test]
fn option_key_outside_the_range_of_the_model_is_refused() {
    let options = serde_json::from_value(serde_json::json!({ "arguments": [{ "3000000000": 1 }] })).unwrap();
    let error = Model::convert(&Project::open(&project()).unwrap(), "App\\Limits\\ArrayArgumentWorkflow", &options).err().map(|error| error.to_string());

    assert_eq!(
        error,
        Some("The option \"arguments\" contains the number 3000000000. The model has only integers from -2147483647 to 2147483647. Give the option \"engine\": \"run\".".into())
    );
}

#[test]
fn long_chains_of_classes_and_constants_are_refused() {
    let audit = |project: &Path| {
        let output = Command::new(env!("CARGO_BIN_EXE_twa")).arg("audit").arg(project).arg(project.join("output")).output().unwrap();
        let error = serde_json::from_slice::<Value>(&output.stdout).map(|report| report["classes"][0]["error"].clone()).unwrap_or_default();
        (output.status.code(), error, String::from_utf8(output.stderr).unwrap())
    };
    let hierarchy = chain("hierarchy", "", "return 1;");
    let source = std::fs::read_to_string(hierarchy.join("src/Chain.php")).unwrap();
    std::fs::write(hierarchy.join("src/Chain.php"), source.replace("final class Chain", "final class Chain extends Base0")).unwrap();
    for level in 0..3000 {
        let parent = if level < 2999 { format!(" extends Base{}", level + 1) } else { String::new() };
        std::fs::write(hierarchy.join(format!("src/Base{level}.php")), format!("<?php\n\nnamespace Limits;\n\nabstract class Base{level}{parent}\n{{\n}}\n"))
            .unwrap();
    }
    let constants: String = (1..3000).map(|level| format!("    const C{level} = self::C{} + 1;\n", level - 1)).collect();
    let class_constants = chain("class-constants", &format!("    const C0 = 1;\n{constants}"), "return self::C2999;");
    let global_constants = chain("global-constants", "", "return C2999;");
    let source = std::fs::read_to_string(global_constants.join("src/Chain.php")).unwrap();
    let constants: String = (1..3000).map(|level| format!("const C{level} = C{} + 1;\n", level - 1)).collect();
    std::fs::write(
        global_constants.join("src/Chain.php"),
        source.replace("#[WorkflowInterface]", &format!("const C0 = 1;\n{constants}\n#[WorkflowInterface]")),
    )
    .unwrap();

    assert_eq!(
        [audit(&hierarchy), audit(&class_constants), audit(&global_constants)],
        [
            (
                Some(2),
                Value::from("The chain of classes or constants at Limits\\Base499 is longer than 500 levels. Make the chain shorter."),
                NOTHING_CHECKED.to_string()
            ),
            (Some(2), Value::from(NESTED.replace("Chain.php:15", "Chain.php:2844").trim_end()), NOTHING_CHECKED.to_string()),
            (Some(2), Value::from(NESTED.replace("Chain.php:15", "Chain.php:2758").trim_end()), NOTHING_CHECKED.to_string())
        ]
    );
}

#[test]
fn audit_refuses_only_the_class_of_an_unreadable_file() {
    let project = chain("unreadable", "", "return 1;");
    let source = std::fs::read_to_string(project.join("src/Chain.php")).unwrap();
    for (class, body) in [
        ("Broken", "return 1 +;".to_string()),
        ("Deep", format!("return 1{};", " . 1".repeat(600))),
        ("Limit", format!("return {}1{};", "(".repeat(600), ")".repeat(600))),
    ] {
        std::fs::write(project.join(format!("src/{class}.php")), source.replace("class Chain", &format!("class {class}")).replace("return 1;", &body)).unwrap();
    }
    let broken = "Unexpected token `Semicolon` in Broken.php:15. Correct the syntax of the file.".to_string();
    let deep = NESTED.replace("Chain.php", "Deep.php").trim_end().to_string();
    let limit =
        NESTED.replace("The code is nested deeper than 500 levels in Chain.php", "Maximum recursion depth exceeded in Limit.php").trim_end().to_string();
    let output = Command::new(env!("CARGO_BIN_EXE_twa")).arg("audit").arg(&project).arg(project.join("output")).output().unwrap();
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let classes: Vec<_> = report["classes"].as_array().unwrap().iter().map(|class| (class["class"].clone(), class["error"].clone())).collect();

    assert_eq!(
        (output.status.code(), classes, report["summary"]["checked"].clone()),
        (
            Some(0),
            vec![
                (Value::from("Limits\\Broken"), Value::from(broken.clone())),
                (Value::from("Limits\\Chain"), Value::Null),
                (Value::from("Limits\\Deep"), Value::from(deep.clone())),
                (Value::from("Limits\\Limit"), Value::from(limit.clone())),
            ],
            Value::from(1)
        )
    );
    assert_eq!(run(&["lint", project.to_str().unwrap()]), (Some(2), format!("{broken}\n{deep}\n{limit}\n")));
}

#[test]
fn parents_whose_names_differ_in_case_are_a_cycle() {
    let project = chain("case-cycle", "", "return 1;");
    let source = std::fs::read_to_string(project.join("src/Chain.php")).unwrap();
    std::fs::write(project.join("src/Chain.php"), source.replace("final class Chain", "final class Chain extends A")).unwrap();
    std::fs::write(project.join("src/A.php"), "<?php\n\nnamespace Limits;\n\nabstract class A extends b\n{\n}\n").unwrap();
    std::fs::write(project.join("src/B.php"), "<?php\n\nnamespace Limits;\n\nabstract class B extends a\n{\n}\n").unwrap();
    let project = project.to_str().unwrap();
    let audit = Command::new(env!("CARGO_BIN_EXE_twa")).args(["audit", project, &format!("{project}/audit")]).output().unwrap();
    let report: Value = serde_json::from_slice(&audit.stdout).unwrap();
    let cycle = "The class Limits\\a extends itself. Remove the cycle from the parents of the class.";

    assert_eq!(
        [
            run(&["check", project, "Limits\\Chain", &format!("{project}/output")]),
            run(&["lint", project, "Limits\\Chain"]),
            (audit.status.code(), report["classes"][0]["error"].as_str().unwrap_or_default().to_string() + "\n"),
        ],
        [(Some(2), format!("{cycle}\n")), (Some(2), format!("{cycle}\n")), (Some(2), format!("{cycle}\n"))]
    );
}

#[test]
fn time_limit_ends_a_check_of_many_eventual_rules() {
    let directory = twa::temp_directory("eventual").unwrap();
    std::fs::create_dir_all(&directory).unwrap();
    let rules: serde_json::Map<String, Value> = (0..1000).map(|index| (format!("Ends{index}"), serde_json::json!({ "eventually": "finished" }))).collect();
    std::fs::write(directory.join("options.json"), serde_json::json!({ "rules": rules, "seconds": 1 }).to_string()).unwrap();
    let mut check = Command::new(env!("CARGO_BIN_EXE_twa"));
    check.arg("check").arg(project()).arg("App\\TimerWorkflow").arg(directory.join("model")).arg(directory.join("options.json"));
    let result = bounded(&mut check, Duration::from_secs(60)).map(|output| {
        let outcomes: Vec<Value> = serde_json::from_slice(&output.stdout).unwrap();
        let stopped = outcomes.iter().filter(|outcome| outcome["verdict"] == "undetermined").map(|outcome| outcome["message"].clone()).collect::<Vec<_>>();
        let held = outcomes.iter().filter(|outcome| outcome["verdict"] == "holds").count();
        (output.status.code(), held + stopped.len(), stopped.last().cloned())
    });
    std::fs::remove_dir_all(&directory).unwrap();

    assert_eq!(
        result,
        Some((Some(3), 1000, Some(Value::from("The check stopped at the time limit of 1 seconds. Give the option maxOperations or a smaller world."))))
    );
}

fn misordered(name: &str, call: &str) -> Option<String> {
    let project = chain(name, "    private function pair(int $a, int $b): int { return $a * 10 + $b; }", &format!("return $this->{call};"));
    Model::convert(&Project::open(&project).unwrap(), "Limits\\Chain", &ModelOptions::default()).err().map(|error| error.to_string())
}

#[test]
fn positional_argument_after_a_named_argument_does_not_compile() {
    assert_eq!(
        misordered("positional-after-named", "pair(a: 1, 2)"),
        Some("PHP does not compile the call: Cannot use positional argument after named argument in Chain.php:15. Correct the order of the arguments.".into())
    );
}

#[test]
fn argument_unpacking_after_a_named_argument_does_not_compile() {
    assert_eq!(
        misordered("unpacking-after-named", "pair(a: 1, ...[2])"),
        Some("PHP does not compile the call: Cannot use argument unpacking after named arguments in Chain.php:15. Correct the order of the arguments.".into())
    );
}

#[test]
fn positional_argument_after_argument_unpacking_does_not_compile() {
    assert_eq!(
        misordered("positional-after-unpacking", "pair(...[1], 2)"),
        Some(
            "PHP does not compile the call: Cannot use positional argument after argument unpacking in Chain.php:15. Correct the order of the arguments."
                .into()
        )
    );
}
