use crate::support::project;
use serde_json::{Value, json};
use std::path::Path;
use std::process::{Command, Output};
use twa::{Finding, Model, ModelOptions, Project, lint};

fn findings(workflow: &str) -> Vec<Finding> {
    lint(&project(), &format!("App\\Lint\\{workflow}")).unwrap()
}

fn system_findings(reason: &str) -> Vec<Finding> {
    findings("SystemWorkflow").into_iter().filter(|finding| finding.reason == reason).collect()
}

fn found(workflow: &str, construct: &str, reason: &str, place: [u32; 4]) -> Finding {
    found_in(workflow, construct, reason, place, &[])
}

fn found_in(workflow: &str, construct: &str, reason: &str, [line, column, start, end]: [u32; 4], calls: &[&str]) -> Finding {
    let mut chain = vec![format!("App\\Lint\\{workflow}::run")];
    chain.extend(calls.iter().map(|call| call.to_string()));

    Finding { construct: construct.into(), reason: reason.into(), file: format!("workflows/Lint/{workflow}.php"), line, column, start, end, chain }
}

fn run(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_twa")).arg("lint").args(arguments).output().unwrap()
}

#[test]
fn wall_clock() {
    let workflow = "WallClockWorkflow";

    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "time()", "wall clock", [18, 19, 310, 315]),
            found(workflow, "mktime()", "wall clock", [18, 28, 319, 325]),
            found(workflow, "new DateTimeImmutable()", "wall clock", [19, 19, 365, 389]),
            found(workflow, "new DateTime()", "wall clock", [19, 45, 391, 411]),
            found(workflow, "Carbon\\CarbonImmutable::now()", "wall clock", [20, 16, 468, 490]),
        ]
    );
    assert_eq!(system_findings("wall clock"), vec![found("SystemWorkflow", "gettimeofday()", "wall clock", [16, 9, 246, 258])]);
}

#[test]
fn random_value() {
    let workflow = "RandomValueWorkflow";

    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "random_int()", "random value", [18, 17, 304, 314]),
            found(workflow, "uniqid()", "random value", [18, 35, 322, 328]),
            found(workflow, "Ramsey\\Uuid\\Uuid::uuid4()", "random value", [18, 45, 332, 345]),
        ]
    );
    assert_eq!(system_findings("random value"), vec![found("SystemWorkflow", "openssl_random_pseudo_bytes()", "random value", [17, 9, 270, 297])]);
}

#[test]
fn blocking_sleep() {
    let workflow = "SleepWorkflow";

    assert_eq!(
        findings(workflow),
        vec![found(workflow, "sleep()", "blocking sleep", [17, 9, 268, 273]), found(workflow, "usleep()", "blocking sleep", [18, 9, 286, 293])]
    );
}

#[test]
fn dropped_promise() {
    let workflow = "DroppedPromiseWorkflow";

    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "$this->activities->bookHotel()", "dropped promise", [29, 9, 664, 699]),
            found(workflow, "$child->run()", "dropped promise", [30, 9, 709, 727]),
            found(workflow, "Workflow::await()", "dropped promise", [31, 9, 737, 776]),
            found(workflow, "Workflow::awaitWithTimeout()", "dropped promise", [32, 9, 786, 839]),
            found(workflow, "Workflow::timer()", "dropped promise", [33, 9, 849, 867]),
            found(workflow, "Workflow::executeActivity()", "dropped promise", [34, 9, 877, 924]),
            found(workflow, "Workflow::executeChildWorkflow()", "dropped promise", [35, 9, 934, 973]),
            found(workflow, "$this->activities->bookHotel()", "dropped promise", [36, 18, 992, 1027]),
            found(workflow, "$this->activities->reserveCar()", "dropped promise", [37, 19, 1047, 1083]),
            found(workflow, "$this->activities->bookFlight()", "dropped promise", [38, 30, 1114, 1150]),
            found(workflow, "$this->activities->bookHotel()", "dropped promise", [41, 13, 1210, 1245]),
        ]
    );
}

#[test]
fn model_refuses_the_workflow_with_the_dropped_promises() {
    let project = Project::open(&project()).unwrap();

    let error = Model::convert(&project, "App\\Lint\\DroppedPromiseWorkflow", &ModelOptions::default()).err();

    assert_eq!(
        error.map(|error| error.to_string()),
        Some("Unsupported variable argument of the built-in function similar_text(), which the model does not know in DroppedPromiseWorkflow.php:44.".into())
    );
}

#[test]
fn used_promise_is_no_finding() {
    assert_eq!(findings("UsedPromiseWorkflow"), vec![]);
}

#[test]
fn input_or_output() {
    let workflow = "InputOutputWorkflow";

    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "file_get_contents()", "input or output", [16, 17, 259, 276]),
            found(workflow, "new PDO()", "input or output", [17, 23, 315, 342])
        ]
    );
    assert_eq!(
        system_findings("input or output"),
        vec![
            found("SystemWorkflow", "file_exists()", "input or output", [18, 9, 310, 321]),
            found("SystemWorkflow", "is_file()", "input or output", [19, 9, 336, 343]),
            found("SystemWorkflow", "is_dir()", "input or output", [20, 9, 358, 364]),
            found("SystemWorkflow", "stat()", "input or output", [21, 9, 379, 383]),
            found("SystemWorkflow", "filemtime()", "input or output", [22, 9, 398, 407]),
        ]
    );
}

#[test]
fn process() {
    let workflow = "ProcessWorkflow";

    assert_eq!(
        findings(workflow),
        vec![found(workflow, "exec()", "process", [16, 9, 247, 251]), found(workflow, "backtick operator", "process", [18, 16, 275, 283])]
    );
    assert_eq!(system_findings("process"), vec![found("SystemWorkflow", "pcntl_exec()", "process", [23, 9, 422, 432])]);
}

#[test]
fn environment() {
    let workflow = "EnvironmentWorkflow";

    assert_eq!(
        findings(workflow),
        vec![found(workflow, "getenv()", "environment", [16, 17, 259, 265]), found(workflow, "$_ENV", "environment", [16, 35, 277, 282])]
    );
    assert_eq!(
        system_findings("environment"),
        vec![
            found("SystemWorkflow", "getcwd()", "environment", [24, 9, 447, 453]),
            found("SystemWorkflow", "$_REQUEST", "environment", [25, 9, 465, 474]),
            found("SystemWorkflow", "date_default_timezone_get()", "environment", [26, 9, 484, 509]),
        ]
    );
}

#[test]
fn output() {
    let workflow = "OutputWorkflow";

    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "echo", "output", [16, 9, 246, 259]),
            found(workflow, "print", "output", [17, 9, 268, 279]),
            found(workflow, "print_r()", "output", [18, 9, 289, 296])
        ]
    );
    assert_eq!(
        system_findings("output"),
        vec![found("SystemWorkflow", "var_export()", "output", [27, 9, 521, 531]), found("SystemWorkflow", "vprintf()", "output", [28, 9, 544, 551]),]
    );
}

#[test]
fn shared_state() {
    let workflow = "SharedStateWorkflow";

    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "static $calls", "shared state", [19, 9, 324, 342]),
            found(workflow, "global $config", "shared state", [20, 9, 351, 366]),
            found(workflow, "self::$runs", "shared state", [21, 9, 375, 386]),
            found(workflow, "static::$cache", "shared state", [22, 9, 398, 412]),
            found(workflow, "$GLOBALS", "shared state", [22, 34, 423, 431]),
        ]
    );
    assert_eq!(
        system_findings("shared state"),
        vec![
            found("SystemWorkflow", "ini_set()", "shared state", [29, 9, 572, 579]),
            found("SystemWorkflow", "date_default_timezone_set()", "shared state", [30, 9, 608, 633]),
        ]
    );
}

#[test]
fn object_identity() {
    let workflow = "ObjectIdentityWorkflow";

    assert_eq!(findings(workflow), vec![found(workflow, "spl_object_id()", "object identity", [16, 16, 261, 274])]);
}

#[test]
fn clean_workflow() {
    assert_eq!(findings("CleanWorkflow"), vec![]);
}

#[test]
fn finding_two_calls_deep() {
    let workflow = "DeepCallWorkflow";

    assert_eq!(
        findings(workflow),
        vec![Finding {
            file: "workflows/Lint/Tax.php".into(),
            ..found_in(workflow, "date()", "wall clock", [11, 16, 132, 136], &["App\\Lint\\Pricing::total", "App\\Lint\\Tax::rate"])
        }]
    );
}

#[test]
fn side_effect_closure() {
    assert_eq!(findings("SideEffectWorkflow"), vec![]);
}

#[test]
fn vendor_call() {
    assert_eq!(findings("VendorCallWorkflow"), vec![]);
}

#[test]
fn recursion() {
    let workflow = "RecursionWorkflow";

    assert_eq!(
        findings(workflow),
        vec![found_in(workflow, "rand()", "random value", [26, 59, 498, 502], &["App\\Lint\\RecursionWorkflow::even", "App\\Lint\\RecursionWorkflow::odd"])]
    );
}

#[test]
fn trait_method() {
    let workflow = "TraitWorkflow";

    assert_eq!(
        findings(workflow),
        vec![Finding {
            file: "workflows/Lint/Clock.php".into(),
            ..found_in(workflow, "hrtime()", "wall clock", [11, 16, 123, 129], &["App\\Lint\\Clock::stamp"])
        }]
    );
}

#[test]
fn closure() {
    let workflow = "ClosureWorkflow";

    assert_eq!(findings(workflow), vec![found(workflow, "mt_rand()", "random value", [18, 70, 382, 389])]);
}

#[test]
fn namespaced_function_with_a_built_in_name() {
    assert_eq!(findings("ShadowedFunctionWorkflow"), vec![]);
}

#[test]
fn workflow_that_the_converter_refuses() {
    let workflow = "DoWhileWorkflow";

    assert_eq!(findings(workflow), vec![found(workflow, "mt_rand()", "random value", [18, 23, 306, 313])]);
}

#[test]
fn exit_code_after_a_run() {
    let output = run(&[project().to_str().unwrap(), "App\\Lint\\CleanWorkflow"]);

    assert_eq!((output.status.code(), String::from_utf8(output.stdout).unwrap()), (Some(0), "[]\n".to_string()));
}

#[test]
fn exit_code_on_an_error() {
    let output = run(&[project().to_str().unwrap(), "App\\Lint\\MissingWorkflow"]);

    assert_eq!(
        (output.status.code(), String::from_utf8(output.stderr).unwrap()),
        (Some(2), "The class App\\Lint\\MissingWorkflow does not exist. Give the name of a workflow class.\n".to_string())
    );
}

#[test]
fn exit_code_on_wrong_usage() {
    let output = run(&[project().to_str().unwrap(), "App\\Lint\\CleanWorkflow", "App\\Lint\\CleanWorkflow"]);

    assert_eq!((output.status.code(), String::from_utf8(output.stderr).unwrap()), (Some(2), "Usage: twa lint <project> [<workflow class>]\n".to_string()));
}

#[test]
fn explicit_timestamp() {
    let workflow = "TimestampWorkflow";

    assert_eq!(findings(workflow), vec![found(workflow, "gmmktime()", "wall clock", [19, 13, 469, 477])]);
}

#[test]
fn project_static_methods() {
    let workflow = "ProjectClockWorkflow";

    assert_eq!(findings(workflow), vec![found_in(workflow, "rand()", "random value", [26, 16, 446, 450], &["App\\Lint\\ProjectClockWorkflow::random"])]);
}

#[test]
fn date_constructor() {
    let workflow = "NamedDateWorkflow";

    assert_eq!(
        findings(workflow),
        vec![found(workflow, "new datetime()", "wall clock", [17, 13, 270, 285]), found(workflow, "new DateTimeImmutable()", "wall clock", [18, 13, 299, 338])]
    );
}

#[test]
fn date_format() {
    let workflow = "DateFormatWorkflow";

    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "DateTime::createFromFormat()", "wall clock", [17, 13, 271, 311]),
            found(workflow, "DateTimeImmutable::createFromFormat()", "wall clock", [18, 13, 325, 384]),
            found(workflow, "date_create_from_format()", "wall clock", [19, 13, 398, 421]),
        ]
    );
}

#[test]
fn property_hook_and_parameter_default() {
    let workflow = "PropertyHookWorkflow";

    assert_eq!(
        findings(workflow),
        vec![
            found_in(workflow, "time()", "wall clock", [20, 16, 336, 340], &["App\\Lint\\PropertyHookWorkflow::$stamp"]),
            found_in(workflow, "new DateTime()", "wall clock", [23, 45, 395, 410], &["App\\Lint\\PropertyHookWorkflow::read"]),
        ]
    );
}

#[test]
fn side_effect_arguments() {
    let workflow = "SideEffectArgumentsWorkflow";

    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "time()", "wall clock", [18, 59, 454, 458]),
            found(workflow, "hrtime()", "wall clock", [19, 93, 556, 562]),
            found_in(workflow, "getenv()", "environment", [24, 17, 645, 651], &["App\\Lint\\SideEffectArgumentsWorkflow::build"]),
        ]
    );
}

#[test]
fn method_dispatch() {
    let workflow = "DispatchWorkflow";

    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "uniqid()", "random value", [31, 47, 736, 742]),
            found_in(workflow, "time()", "wall clock", [13, 45, 271, 275], &["App\\Lint\\DispatchBase::values", "App\\Lint\\DispatchBase::clock"]),
            found_in(workflow, "getenv()", "environment", [14, 38, 318, 324], &["App\\Lint\\DispatchBase::values", "App\\Lint\\DispatchBase::zone"]),
            found_in(workflow, "hrtime()", "wall clock", [15, 41, 374, 380], &["App\\Lint\\ReadsParent::fromParent", "App\\Lint\\DispatchBase::stamp"]),
        ]
    );
}

#[test]
fn shortest_chain() {
    let workflow = "ShortestWorkflow";

    assert_eq!(findings(workflow), vec![found_in(workflow, "time()", "wall clock", [12, 44, 195, 199], &["App\\Lint\\BaseClock::tick"]),]);
}

#[test]
fn typed_and_parenthesized_receivers() {
    let workflow = "ReceiverWorkflow";

    assert_eq!(
        findings(workflow),
        vec![
            found_in(workflow, "hrtime()", "wall clock", [13, 38, 237, 243], &["App\\Lint\\ClockSource::stamp"]),
            found_in(workflow, "time()", "wall clock", [12, 37, 190, 194], &["App\\Lint\\ReceiverWorkflow::read", "App\\Lint\\ClockSource::tick"]),
        ]
    );
}

#[test]
fn first_class_functions() {
    let workflow = "CallableWorkflow";

    assert_eq!(
        findings(workflow),
        vec![found(workflow, "time()", "wall clock", [16, 18, 257, 261]), found(workflow, "getdate()", "wall clock", [18, 37, 340, 348]),]
    );
}

#[test]
fn static_array_writes() {
    let workflow = "StaticWriteWorkflow";

    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "self::$x", "shared state", [16, 10, 252, 260]),
            found(workflow, "self::$a", "shared state", [17, 15, 283, 291]),
            found(workflow, "self::$a", "shared state", [18, 21, 317, 325]),
        ]
    );
}

#[test]
fn general_usage_lists_lint_last() {
    let output = Command::new(env!("CARGO_BIN_EXE_twa")).output().unwrap();
    let usage = "Usage: twa [check [--text]] <project> <workflow class> <output> [<options.json>]
       (check with no rule, no formula and no \"standard\" option runs the standard checks.)
       twa audit [--text] [--seconds <n>] [--memory <total MB>] <project> <output>
       twa snapshot <project> <workflow class> <file> [<options.json>]
       twa compatible --snapshot <file> <project> <class> <output>
       twa test [--text] [--seconds <n>] [--memory <total MB>] <project> <rule file or directory> <output>
       twa compatible <project> <old class> <new class> <output> [<options.json>]
       twa compatible --against <git ref> <project> <class> <output> [<options.json>]
       twa conform <project> <workflow class> <output> <options.json> <history.json>
       twa mago-worker <project>
       twa lint <project> [<workflow class>]
";

    assert_eq!((output.status.code(), String::from_utf8(output.stderr).unwrap()), (Some(2), usage.to_string()));
}

#[test]
fn exit_code_for_finding() {
    assert_eq!(run(&[project().to_str().unwrap(), "App\\Lint\\TimestampWorkflow"]).status.code(), Some(1));
}

#[test]
fn missing_timestamp() {
    let workflow = "MissingTimestamp";
    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "date()", "wall clock", [16, 9, 248, 252]),
            found(workflow, "gmdate()", "wall clock", [17, 9, 273, 279]),
            found(workflow, "idate()", "wall clock", [18, 9, 300, 305]),
            found(workflow, "getdate()", "wall clock", [19, 9, 326, 333]),
            found(workflow, "localtime()", "wall clock", [20, 9, 349, 358]),
            found(workflow, "date_create()", "wall clock", [21, 9, 387, 398]),
            found(workflow, "date_create_immutable()", "wall clock", [22, 9, 415, 436])
        ]
    );
}

#[test]
fn relative_date() {
    let workflow = "RelativeDate";
    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "new DateTime()", "wall clock", [16, 9, 244, 272]),
            found(workflow, "new DateTimeImmutable()", "wall clock", [17, 9, 282, 314]),
            found(workflow, "new DateTime()", "wall clock", [18, 9, 324, 346])
        ]
    );
}

#[test]
fn partial_format() {
    let workflow = "PartialFormat";
    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "DateTime::createFromFormat()", "wall clock", [18, 9, 277, 324]),
            found(workflow, "date_create_immutable_from_format()", "wall clock", [19, 9, 334, 367])
        ]
    );
}

#[test]
fn default_randomizer() {
    let workflow = "DefaultRandomizer";
    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "Random\\Randomizer::getInt()", "random value", [16, 9, 249, 275]),
            found(workflow, "Random\\Randomizer::getBytes()", "random value", [18, 9, 338, 340])
        ]
    );
}

#[test]
fn file_metadata() {
    let workflow = "FileMetadata";
    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "filesize()", "input or output", [16, 9, 244, 252]),
            found(workflow, "filemtime()", "input or output", [17, 9, 267, 276]),
            found(workflow, "is_file()", "input or output", [18, 9, 291, 298]),
            found(workflow, "file_exists()", "input or output", [19, 9, 313, 324]),
            found(workflow, "scandir()", "input or output", [20, 9, 339, 346]),
            found(workflow, "glob()", "input or output", [21, 9, 361, 365]),
            found(workflow, "new DirectoryIterator()", "input or output", [22, 9, 380, 407]),
            found(workflow, "new FilesystemIterator()", "input or output", [23, 9, 417, 445])
        ]
    );
}

#[test]
fn process_information() {
    let workflow = "ProcessInformation";
    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "get_loaded_extensions()", "environment", [16, 9, 250, 271]),
            found(workflow, "get_current_user()", "environment", [17, 9, 283, 299]),
            found(workflow, "gethostname()", "environment", [18, 9, 311, 322]),
            found(workflow, "php_uname()", "environment", [19, 9, 334, 343]),
            found(workflow, "sys_getloadavg()", "environment", [20, 9, 355, 369]),
            found(workflow, "memory_get_usage()", "environment", [21, 9, 381, 397]),
            found(workflow, "getmypid()", "environment", [22, 9, 409, 417])
        ]
    );
}

#[test]
fn explicit_output() {
    let workflow = "ExplicitOutput";
    assert_eq!(
        findings(workflow),
        vec![found(workflow, "print_r()", "output", [16, 9, 246, 253]), found(workflow, "var_export()", "output", [17, 9, 275, 285])]
    );
}

#[test]
fn static_reference() {
    let workflow = "StaticReference";
    assert_eq!(findings(workflow), vec![found(workflow, "self::$n", "shared state", [19, 18, 316, 322])]);
}

#[test]
fn static_array_changes() {
    let workflow = "StaticArrayChanges";
    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "self::$a", "shared state", [18, 20, 296, 304]),
            found(workflow, "self::$a", "shared state", [19, 23, 332, 340]),
            found(workflow, "self::$a", "shared state", [20, 14, 359, 367])
        ]
    );
}

#[test]
fn after_return() {
    let workflow = "AfterReturn";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn after_throw() {
    let workflow = "AfterThrow";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn false_branch() {
    let workflow = "FalseBranch";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn stored_closure() {
    let workflow = "StoredClosure";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn stored_arrow() {
    let workflow = "StoredArrow";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn stored_callable() {
    let workflow = "StoredCallable";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn complete_format() {
    let workflow = "CompleteFormat";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn unpacked_timestamp() {
    let workflow = "UnpackedTimestamp";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn unknown_date() {
    let workflow = "UnknownDate";
    assert_eq!(findings(workflow), vec![found(workflow, "new DateTimeImmutable()", "wall clock", [16, 9, 256, 303])]);
}

#[test]
fn date_from_the_data_of_the_run_is_no_clock() {
    assert_eq!(findings("GivenDateWorkflow"), vec![]);
}

#[test]
fn date_that_depends_on_the_current_time() {
    let places = findings("CurrentDateWorkflow").into_iter().map(|finding| (finding.construct, finding.reason, finding.line)).collect::<Vec<_>>();
    let clock = |construct: &str, line: u32| (construct.to_string(), "wall clock".into(), line);

    assert_eq!(
        places,
        [
            clock("new DateTimeImmutable()", 20),
            clock("new DateTimeImmutable()", 21),
            clock("new DateTimeImmutable()", 22),
            clock("new DateTimeImmutable()", 23),
            clock("new DateTime()", 24),
            clock("new DateTime()", 25),
            clock("date_create()", 26),
            clock("date_create_immutable()", 27),
            clock("strtotime()", 28),
            clock("Carbon\\Carbon::parse()", 29),
            clock("new Carbon\\Carbon()", 30),
        ]
    );
}

#[test]
fn string_function() {
    let workflow = "StringFunction";
    assert_eq!(findings(workflow), vec![found(workflow, "time()", "wall clock", [17, 16, 274, 276])]);
}

#[test]
fn literal_function() {
    let workflow = "LiteralFunction";
    assert_eq!(findings(workflow), vec![found(workflow, "time()", "wall clock", [16, 16, 254, 262])]);
}

#[test]
fn user_function() {
    let workflow = "UserFunction";
    assert_eq!(findings(workflow), vec![found(workflow, "time()", "wall clock", [16, 31, 266, 272])]);
}

#[test]
fn user_array_function() {
    let workflow = "UserArrayFunction";
    assert_eq!(findings(workflow), vec![found(workflow, "time()", "wall clock", [16, 37, 277, 283])]);
}

#[test]
fn user_method() {
    let workflow = "UserMethod";
    assert_eq!(
        findings(workflow),
        vec![Finding {
            file: "workflows/Lint/CallClock.php".into(),
            ..found_in(workflow, "time()", "wall clock", [11, 16, 137, 141], &["App\\Lint\\CallClock::now"])
        }]
    );
}

#[test]
fn user_array_method() {
    let workflow = "UserArrayMethod";
    assert_eq!(
        findings(workflow),
        vec![Finding {
            file: "workflows/Lint/CallClock.php".into(),
            ..found_in(workflow, "time()", "wall clock", [11, 16, 137, 141], &["App\\Lint\\CallClock::now"])
        }]
    );
}

#[test]
fn invoke_function() {
    let workflow = "InvokeFunction";
    assert_eq!(findings(workflow), vec![found(workflow, "time()", "wall clock", [17, 14, 283, 287])]);
}

#[test]
fn invoke_static() {
    let workflow = "InvokeStatic";
    assert_eq!(
        findings(workflow),
        vec![Finding {
            file: "workflows/Lint/CallClock.php".into(),
            ..found_in(workflow, "time()", "wall clock", [11, 16, 137, 141], &["App\\Lint\\CallClock::now"])
        }]
    );
}

#[test]
fn invoke_method() {
    let workflow = "InvokeMethod";
    assert_eq!(findings(workflow), vec![found_in(workflow, "time()", "wall clock", [21, 16, 336, 340], &["App\\Lint\\InvokeMethod::clock"])]);
}

#[test]
fn map_callback() {
    let workflow = "MapCallback";
    assert_eq!(findings(workflow), vec![found(workflow, "time()", "wall clock", [16, 26, 260, 266])]);
}

#[test]
fn filter_callback() {
    let workflow = "FilterCallback";
    assert_eq!(findings(workflow), vec![found(workflow, "time()", "wall clock", [16, 34, 271, 277])]);
}

#[test]
fn sort_callback() {
    let workflow = "SortCallback";
    assert_eq!(findings(workflow), vec![found(workflow, "time()", "wall clock", [17, 31, 292, 298])]);
}

#[test]
fn walk_callback() {
    let workflow = "WalkCallback";
    assert_eq!(findings(workflow), vec![found(workflow, "time()", "wall clock", [17, 36, 297, 303])]);
}

#[test]
fn first_of_two_callbacks() {
    let workflow = "FirstOfTwoCallbacks";
    assert_eq!(findings(workflow), vec![found(workflow, "time()", "wall clock", [16, 45, 287, 293])]);
}

#[test]
fn callback_of_a_pattern() {
    let workflow = "PatternCallback";
    assert_eq!(findings(workflow), vec![found(workflow, "time()", "wall clock", [16, 71, 309, 315])]);
}

#[test]
fn callback_that_runs_later() {
    let workflow = "LateCallback";
    assert_eq!(findings(workflow), vec![found(workflow, "register_shutdown_function()", "shared state", [16, 16, 251, 277])]);
}

#[test]
fn second_sorted_array_in_a_static_property() {
    let workflow = "SortedTogether";
    assert_eq!(findings(workflow), vec![found(workflow, "self::$labels", "shared state", [19, 51, 354, 367])]);
}

#[test]
fn matches_in_a_static_property() {
    let workflow = "WrittenMatches";
    assert_eq!(findings(workflow), vec![found(workflow, "self::$matches", "shared state", [18, 39, 317, 331])]);
}

#[test]
fn iterator_callback() {
    let workflow = "IteratorCallback";
    assert_eq!(findings(workflow), vec![found(workflow, "time()", "wall clock", [16, 56, 295, 301])]);
}

#[test]
fn local_receiver() {
    let workflow = "LocalReceiver";
    assert_eq!(
        findings(workflow),
        vec![Finding {
            file: "workflows/Lint/CallClock.php".into(),
            ..found_in(workflow, "time()", "wall clock", [16, 16, 205, 209], &["App\\Lint\\CallClock::read"])
        }]
    );
}

#[test]
fn new_receiver() {
    let workflow = "NewReceiver";
    assert_eq!(
        findings(workflow),
        vec![Finding {
            file: "workflows/Lint/CallClock.php".into(),
            ..found_in(workflow, "time()", "wall clock", [16, 16, 205, 209], &["App\\Lint\\CallClock::read"])
        }]
    );
}

#[test]
fn arrow_receiver() {
    let workflow = "ArrowReceiver";
    assert_eq!(
        findings(workflow),
        vec![Finding {
            file: "workflows/Lint/CallClock.php".into(),
            ..found_in(workflow, "time()", "wall clock", [16, 16, 205, 209], &["App\\Lint\\CallClock::read"])
        }]
    );
}

#[test]
fn magic_invoke() {
    let workflow = "MagicInvoke";
    assert_eq!(findings(workflow), vec![found_in(workflow, "time()", "wall clock", [21, 16, 323, 327], &["App\\Lint\\MagicInvoke::__invoke"])]);
}

#[test]
fn magic_read() {
    let workflow = "MagicRead";
    assert_eq!(findings(workflow), vec![found_in(workflow, "time()", "wall clock", [21, 16, 337, 341], &["App\\Lint\\MagicRead::__get"])]);
}

#[test]
fn magic_string() {
    let workflow = "MagicString";
    assert_eq!(findings(workflow), vec![found_in(workflow, "time()", "wall clock", [21, 25, 344, 348], &["App\\Lint\\MagicString::__toString"])]);
}

#[test]
fn forward_date() {
    let workflow = "ForwardDate";
    assert_eq!(findings(workflow), vec![found(workflow, "date()", "wall clock", [17, 31, 307, 313])]);
}

#[test]
fn forward_array_date() {
    let workflow = "ForwardArrayDate";
    assert_eq!(findings(workflow), vec![found(workflow, "date()", "wall clock", [17, 37, 326, 332])]);
}

#[test]
fn constant_method() {
    let workflow = "ConstantMethod";
    assert_eq!(
        findings(workflow),
        vec![Finding {
            file: "workflows/Lint/CallClock.php".into(),
            ..found_in(workflow, "time()", "wall clock", [11, 16, 137, 141], &["App\\Lint\\CallClock::now"])
        }]
    );
}

#[test]
fn trait_alias() {
    let workflow = "TraitAlias";
    assert_eq!(
        findings(workflow),
        vec![Finding {
            file: "workflows/Lint/LiveClock.php".into(),
            ..found_in(workflow, "time()", "wall clock", [11, 16, 124, 128], &["App\\Lint\\LiveClock::now"])
        }]
    );
}

#[test]
fn trait_precedence() {
    let workflow = "TraitPrecedence";
    assert_eq!(
        findings(workflow),
        vec![Finding {
            file: "workflows/Lint/LiveClock.php".into(),
            ..found_in(workflow, "time()", "wall clock", [11, 16, 124, 128], &["App\\Lint\\LiveClock::now"])
        }]
    );
}

#[test]
fn enum_case() {
    let workflow = "EnumCase";
    assert_eq!(
        findings(workflow),
        vec![Finding {
            file: "workflows/Lint/ClockChoice.php".into(),
            ..found_in(workflow, "time()", "wall clock", [13, 16, 142, 146], &["App\\Lint\\ClockChoice::now"])
        }]
    );
}

#[test]
fn enum_static() {
    let workflow = "EnumStatic";
    assert_eq!(
        findings(workflow),
        vec![Finding {
            file: "workflows/Lint/ClockChoice.php".into(),
            ..found_in(workflow, "time()", "wall clock", [18, 16, 217, 221], &["App\\Lint\\ClockChoice::read"])
        }]
    );
}

#[test]
fn joined_function() {
    let workflow = "JoinedFunction";
    assert_eq!(findings(workflow), vec![found(workflow, "getenv()", "environment", [19, 16, 335, 347])]);
}

#[test]
fn class_variable() {
    let workflow = "ClassVariable";
    assert_eq!(findings(workflow), vec![found(workflow, "new PDO()", "input or output", [17, 16, 282, 315])]);
}

#[test]
fn cycle_collection() {
    let workflow = "CycleCollection";
    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "gc_enable()", "shared state", [16, 9, 247, 256]),
            found(workflow, "gc_disable()", "shared state", [17, 9, 268, 278]),
            found(workflow, "gc_collect_cycles()", "shared state", [18, 16, 297, 314])
        ]
    );
}

#[test]
fn temporary_files() {
    let workflow = "TemporaryFiles";
    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "tempnam()", "input or output", [16, 9, 246, 253]),
            found(workflow, "tmpfile()", "input or output", [17, 9, 278, 285]),
            found(workflow, "new SplFileObject()", "input or output", [18, 9, 297, 324]),
            found(workflow, "new SplTempFileObject()", "input or output", [19, 9, 334, 358]),
            found(workflow, "new PDO()", "input or output", [20, 9, 368, 399]),
            found(workflow, "new mysqli()", "input or output", [21, 9, 409, 422])
        ]
    );
}

#[test]
fn dynamic_method() {
    let workflow = "DynamicMethod";
    assert_eq!(
        findings(workflow),
        vec![
            found_in(workflow, "time()", "wall clock", [21, 16, 342, 346], &["App\\Lint\\DynamicMethod::first"]),
            found_in(workflow, "time()", "wall clock", [26, 16, 413, 417], &["App\\Lint\\DynamicMethod::second"])
        ]
    );
}

#[test]
fn dynamic_object() {
    let workflow = "DynamicObject";
    assert_eq!(
        findings(workflow),
        vec![
            Finding {
                file: "workflows/Lint/CallClock.php".into(),
                ..found_in(workflow, "time()", "wall clock", [11, 16, 137, 141], &["App\\Lint\\CallClock::now"])
            },
            Finding {
                file: "workflows/Lint/CallClock.php".into(),
                ..found_in(workflow, "time()", "wall clock", [16, 16, 205, 209], &["App\\Lint\\CallClock::read"])
            }
        ]
    );
}

#[test]
fn dynamic_array() {
    let workflow = "DynamicArray";
    assert_eq!(
        findings(workflow),
        vec![
            found_in(workflow, "time()", "wall clock", [21, 16, 343, 347], &["App\\Lint\\DynamicArray::first"]),
            found_in(workflow, "time()", "wall clock", [26, 16, 414, 418], &["App\\Lint\\DynamicArray::second"])
        ]
    );
}

#[test]
fn unused_local() {
    let workflow = "UnusedLocal";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn unused_property() {
    let workflow = "UnusedProperty";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn effect_property() {
    let workflow = "EffectProperty";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn constant_match() {
    let workflow = "ConstantMatch";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn constant_switch() {
    let workflow = "ConstantSwitch";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn supplied_default() {
    let workflow = "SuppliedDefault";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn dynamic_static() {
    let workflow = "DynamicStatic";
    assert_eq!(findings(workflow), vec![found_in(workflow, "time()", "wall clock", [21, 16, 347, 351], &["App\\Lint\\DynamicStatic::read"])]);
}

#[test]
fn switch_fallthrough() {
    let workflow = "SwitchFallthrough";
    assert_eq!(findings(workflow), vec![found(workflow, "time()", "wall clock", [21, 24, 387, 391])]);
}

#[test]
fn named_default() {
    let workflow = "NamedDefault";
    assert_eq!(findings(workflow), vec![found_in(workflow, "new DateTime()", "wall clock", [20, 47, 444, 459], &["App\\Lint\\NamedDefault::stamp"])]);
}

#[test]
fn indexed_callable() {
    let workflow = "IndexedCallable";
    assert_eq!(findings(workflow), vec![found(workflow, "getenv()", "environment", [18, 16, 326, 348])]);
}

#[test]
fn enum_match() {
    let workflow = "EnumMatch";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn returned_effect() {
    let workflow = "ReturnedEffect";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn nested_match() {
    let workflow = "NestedMatch";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn late_constant() {
    let workflow = "LateConstant";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn enum_method() {
    let workflow = "EnumMethod";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn replaced_capture() {
    let workflow = "ReplacedCapture";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn replay_request() {
    let workflow = "ReplayRequest";
    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "Workflow::isReplaying()", "Replay can change the workflow result or its actions.", [17, 13, 272, 296]),
            found(workflow, "Workflow::timer()", "dropped promise", [18, 13, 312, 330])
        ]
    );
}

#[test]
fn replay_property() {
    let workflow = "ReplayProperty";
    assert_eq!(
        findings(workflow),
        vec![found(workflow, "Workflow::isReplaying()", "Replay can change the workflow result or its actions.", [19, 13, 302, 325])]
    );
}

#[test]
fn replay_return() {
    let workflow = "ReplayReturn";
    assert_eq!(
        findings(workflow),
        vec![found(workflow, "Workflow::isReplaying()", "Replay can change the workflow result or its actions.", [17, 13, 271, 294])]
    );
}

#[test]
fn replay_local() {
    let workflow = "ReplayLocal";
    assert_eq!(
        findings(workflow),
        vec![found(workflow, "Workflow::isReplaying()", "Replay can change the workflow result or its actions.", [18, 13, 353, 361])]
    );
}

#[test]
fn replay_helper() {
    let workflow = "ReplayHelper";
    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "Workflow::isReplaying()", "Replay can change the workflow result or its actions.", [17, 13, 271, 289]),
            found_in(workflow, "Workflow::executeActivity()", "dropped promise", [29, 9, 477, 514], &["App\\Lint\\ReplayHelper::send"])
        ]
    );
}

#[test]
fn replay_log() {
    let workflow = "ReplayLog";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn replay_sdk_log() {
    let workflow = "ReplaySdkLog";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn replay_error_log() {
    let workflow = "ReplayErrorLog";
    assert_eq!(findings(workflow), vec![found(workflow, "error_log()", "output", [18, 13, 313, 322])]);
}

#[test]
fn replay_ternary() {
    let workflow = "ReplayTernary";
    assert_eq!(
        findings(workflow),
        vec![found(workflow, "Workflow::isReplaying()", "Replay can change the workflow result or its actions.", [17, 16, 275, 298])]
    );
}

#[test]
fn replay_match() {
    let workflow = "ReplayMatch";
    assert_eq!(
        findings(workflow),
        vec![found(workflow, "Workflow::isReplaying()", "Replay can change the workflow result or its actions.", [17, 23, 280, 303])]
    );
}

#[test]
fn replay_and() {
    let workflow = "ReplayAnd";
    assert_eq!(
        findings(workflow),
        vec![found(workflow, "Workflow::isReplaying()", "Replay can change the workflow result or its actions.", [17, 9, 264, 287])]
    );
}

#[test]
fn replay_or() {
    let workflow = "ReplayOr";
    assert_eq!(
        findings(workflow),
        vec![found(workflow, "Workflow::isReplaying()", "Replay can change the workflow result or its actions.", [17, 9, 263, 286])]
    );
}

#[test]
fn replay_throw() {
    let workflow = "ReplayThrow";
    assert_eq!(
        findings(workflow),
        vec![found(workflow, "Workflow::isReplaying()", "Replay can change the workflow result or its actions.", [17, 13, 270, 293])]
    );
}

#[test]
fn replay_stub() {
    let workflow = "ReplayStub";
    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "Workflow::isReplaying()", "Replay can change the workflow result or its actions.", [24, 13, 416, 439]),
            found(workflow, "$this->activity->send()", "dropped promise", [25, 13, 455, 478])
        ]
    );
}

#[test]
fn replay_nexus_stub() {
    let workflow = "ReplayNexusStub";
    assert_eq!(
        findings(workflow),
        vec![found(workflow, "Workflow::isReplaying()", "Replay can change the workflow result or its actions.", [24, 13, 416, 439])]
    );
}

#[test]
fn replay_nexus_operation() {
    let workflow = "ReplayNexusOperation";
    assert_eq!(
        findings(workflow),
        vec![found(workflow, "Workflow::isReplaying()", "Replay can change the workflow result or its actions.", [17, 13, 279, 302])]
    );
}

#[test]
fn replay_match_arm() {
    let workflow = "ReplayMatchArm";
    assert_eq!(
        findings(workflow),
        vec![found(workflow, "Workflow::isReplaying()", "Replay can change the workflow result or its actions.", [18, 13, 303, 326])]
    );
}

#[test]
fn random_sources() {
    let workflow = "RandomSources";
    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "password_hash()", "random value", [16, 9, 245, 258]),
            found(workflow, "Illuminate\\Support\\Str::uuid()", "random value", [17, 9, 296, 327]),
            found(workflow, "Symfony\\Component\\Uid\\Ulid::generate()", "random value", [18, 9, 337, 376]),
            found(workflow, "sodium_crypto_secretbox_keygen()", "random value", [19, 9, 386, 416]),
            found(workflow, "Symfony\\Component\\Uid\\Uuid::v7()", "random value", [20, 9, 428, 461]),
            found(workflow, "new Symfony\\Component\\Uid\\UuidV4()", "random value", [21, 9, 471, 506]),
            found(workflow, "openssl_pkey_new()", "random value", [22, 9, 516, 532])
        ]
    );
}

#[test]
fn clock_sources() {
    let workflow = "ClockSources";
    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "IntlCalendar::getNow()", "wall clock", [16, 9, 244, 267]),
            found(workflow, "new Carbon\\Carbon()", "wall clock", [17, 9, 277, 297]),
            found(workflow, "Carbon\\CarbonImmutable::parse()", "wall clock", [18, 9, 307, 349]),
            found(workflow, "strtotime()", "wall clock", [19, 9, 359, 368]),
            found(workflow, "intlcal_get_now()", "wall clock", [20, 9, 393, 408]),
            found(workflow, "Illuminate\\Support\\Carbon::today()", "wall clock", [21, 9, 420, 455])
        ]
    );
}

#[test]
fn fixed_strtotime() {
    let workflow = "FixedStrtotime";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn host_sources() {
    let workflow = "HostSources";
    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "setlocale()", "shared state", [16, 9, 243, 252]),
            found(workflow, "posix_getpid()", "process", [17, 9, 279, 291]),
            found(workflow, "pcntl_getpriority()", "process", [18, 9, 303, 320]),
            found(workflow, "memory_get_peak_usage()", "environment", [19, 9, 332, 353]),
            found(workflow, "getrusage()", "environment", [20, 9, 365, 374]),
            found(workflow, "getmyuid()", "environment", [21, 9, 386, 394])
        ]
    );
}

#[test]
fn stream_sources() {
    let workflow = "StreamSources";
    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "fputs()", "input or output", [16, 9, 245, 250]),
            found(workflow, "fprintf()", "input or output", [17, 9, 273, 280]),
            found(workflow, "opendir()", "input or output", [18, 9, 303, 310]),
            found(workflow, "hash_file()", "input or output", [19, 9, 328, 337]),
            found(workflow, "realpath()", "input or output", [20, 9, 371, 379]),
            found(workflow, "touch()", "input or output", [21, 9, 394, 399]),
            found(workflow, "md5_file()", "input or output", [22, 9, 419, 427]),
            found(workflow, "file_get_contents()", "input or output", [23, 9, 446, 463]),
            found(workflow, "stream_get_contents()", "input or output", [24, 9, 482, 501])
        ]
    );
}

#[test]
fn network_sources() {
    let workflow = "NetworkSources";
    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "gethostbyname()", "network", [16, 9, 246, 259]),
            found(workflow, "gethostbynamel()", "network", [17, 9, 284, 298]),
            found(workflow, "dns_get_record()", "network", [18, 9, 323, 337]),
            found(workflow, "curl_multi_exec()", "network", [19, 9, 362, 377]),
            found(workflow, "socket_read()", "network", [20, 9, 406, 417]),
            found(workflow, "stream_socket_accept()", "network", [21, 9, 439, 459]),
            found(workflow, "mail()", "network", [22, 9, 478, 482])
        ]
    );
}

#[test]
fn vendor_trait_method_of_a_project_class_in_a_closure() {
    let output = run(&[project().to_str().unwrap(), "App\\Lint\\CompensationLogger"]);
    let findings: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();

    assert_eq!(
        (output.status.code(), findings),
        (
            Some(1),
            serde_json::json!([{
                "construct": "file_put_contents()",
                "reason": "input or output",
                "file": "workflows/Lint/Helper/Logger.php",
                "line": 16,
                "column": 9,
                "start": 269,
                "end": 286,
                "chain": ["App\\Lint\\CompensationLogger::run", "Psr\\Log\\LoggerTrait::debug", "App\\Lint\\Helper\\Logger::log"]
            }])
        )
    );
}

fn project_lint(project: &Path) -> (Option<i32>, String, String) {
    let output = run(&[project.to_str().unwrap()]);

    (output.status.code(), String::from_utf8(output.stdout).unwrap(), String::from_utf8(output.stderr).unwrap())
}

fn class_finding(class: &str, construct: &str, reason: &str, file: &str, [line, column, start, end]: [u32; 4], chain: &[&str]) -> Value {
    json!({"class": class, "construct": construct, "reason": reason, "file": file, "line": line, "column": column, "start": start, "end": end, "chain": chain})
}

#[test]
fn project_lint_reports_each_construct_once_with_the_first_class_that_reaches_it() {
    let (_, stdout, _) = project_lint(&project().join("project-lint"));
    let (first, second) = ("Example\\FirstWorkflow", "Example\\SecondWorkflow");

    assert_eq!(
        serde_json::from_str::<Value>(&stdout).unwrap(),
        json!([
            class_finding(first, "random_int()", "random value", "src/FirstWorkflow.php", [16, 31, 266, 276], &["Example\\FirstWorkflow::run"]),
            class_finding(first, "rand()", "random value", "src/FirstWorkflow.php", [16, 49, 284, 288], &["Example\\FirstWorkflow::run"]),
            class_finding(first, "time()", "wall clock", "src/Clock.php", [11, 16, 132, 136], &["Example\\FirstWorkflow::run", "Example\\Clock::now"]),
            class_finding(second, "random_int()", "random value", "src/SecondWorkflow.php", [16, 31, 267, 277], &["Example\\SecondWorkflow::run"]),
            class_finding(second, "rand()", "random value", "src/SecondWorkflow.php", [16, 49, 285, 289], &["Example\\SecondWorkflow::run"]),
        ])
    );
}

#[test]
fn project_lint_gives_the_error_of_an_unreadable_class() {
    let (code, _, stderr) = project_lint(&project().join("project-lint"));

    assert_eq!(
        (code, stderr.as_str()),
        (
            Some(2),
            "The class Example\\EmptyWorkflow has no workflow method. Give a class with a method that has the attribute #[Temporal\\Workflow\\WorkflowMethod].\n"
        )
    );
}

#[test]
fn project_lint_exits_with_one_for_a_finding() {
    let (code, stdout, stderr) = project_lint(Path::new("tests/php/audit"));

    assert_eq!(
        (code, serde_json::from_str::<Value>(&stdout).unwrap(), stderr.as_str()),
        (
            Some(1),
            json!([
                class_finding("Example\\Pending", "time()", "wall clock", "src/Pending.php", [18, 16, 315, 319], &["Example\\Pending::clock"]),
                class_finding(
                    "Example\\Pending",
                    "Workflow::executeActivity()",
                    "dropped promise",
                    "src/Pending.php",
                    [24, 20, 403, 500],
                    &["Example\\Pending::run"]
                )
            ]),
            ""
        )
    );
}

#[test]
fn vendor_class_cycle_stops_lint() {
    let root = twa::temp_directory("lint-cycle").unwrap();
    let files = [
        ("composer.json", r#"{"autoload": {"psr-4": {"App\\": "src"}}}"#),
        ("vendor/composer/installed.json", r#"{"packages": [{"install-path": "../acme", "autoload": {"psr-4": {"Acme\\": "src"}}}]}"#),
        ("vendor/acme/src/First.php", "<?php\nnamespace Acme;\nclass First extends Second {}\n"),
        ("vendor/acme/src/Second.php", "<?php\nnamespace Acme;\nclass Second extends First {}\n"),
        (
            "src/Child.php",
            "<?php\nnamespace App;\nuse Temporal\\Workflow\\WorkflowInterface;\nuse Temporal\\Workflow\\WorkflowMethod;\n\
            #[WorkflowInterface]\nclass Child extends \\Acme\\First\n{\n    #[WorkflowMethod]\n    public function run() { return $this->helper(); }\n}\n",
        ),
    ];
    for (name, text) in files {
        std::fs::create_dir_all(root.join(name).parent().unwrap()).unwrap();
        std::fs::write(root.join(name), text).unwrap();
    }
    let output = run(&[root.to_str().unwrap(), "App\\Child"]);
    std::fs::remove_dir_all(&root).unwrap();

    assert_eq!(
        (output.status.code(), String::from_utf8(output.stderr).unwrap()),
        (Some(2), "The class Acme\\First extends itself. Remove the cycle from the parents of the class.\n".to_string())
    );
}

#[test]
fn replay_argument() {
    let workflow = "ReplayArgument";
    assert_eq!(
        findings(workflow),
        vec![found(workflow, "Workflow::isReplaying()", "Replay can change the workflow result or its actions.", [17, 49, 309, 338])]
    );
}

#[test]
fn replay_argument_variable() {
    let workflow = "ReplayArgumentVariable";
    assert_eq!(
        findings(workflow),
        vec![found(workflow, "Workflow::isReplaying()", "Replay can change the workflow result or its actions.", [18, 31, 351, 359])]
    );
}

#[test]
fn replay_argument_helper() {
    let workflow = "ReplayArgumentHelper";
    assert_eq!(
        findings(workflow),
        vec![found(workflow, "Workflow::isReplaying()", "Replay can change the workflow result or its actions.", [17, 31, 297, 319])]
    );
}

#[test]
fn replay_stored_value() {
    let workflow = "ReplayStoredValue";
    assert_eq!(
        findings(workflow),
        vec![found(workflow, "Workflow::isReplaying()", "Replay can change the workflow result or its actions.", [19, 26, 325, 348])]
    );
}

#[test]
fn replay_result() {
    let workflow = "ReplayResult";
    assert_eq!(
        findings(workflow),
        vec![found(workflow, "Workflow::isReplaying()", "Replay can change the workflow result or its actions.", [17, 16, 274, 297])]
    );
}

#[test]
fn replay_loop() {
    let workflow = "ReplayLoop";
    assert_eq!(
        findings(workflow),
        vec![found(workflow, "Workflow::isReplaying()", "Replay can change the workflow result or its actions.", [17, 16, 272, 296])]
    );
}

#[test]
fn replay_switch() {
    let workflow = "ReplaySwitch";
    assert_eq!(
        findings(workflow),
        vec![found(workflow, "Workflow::isReplaying()", "Replay can change the workflow result or its actions.", [17, 17, 275, 298])]
    );
}

#[test]
fn replay_callback() {
    let workflow = "ReplayCallback";
    assert_eq!(
        findings(workflow),
        vec![found(workflow, "Workflow::isReplaying()", "Replay can change the workflow result or its actions.", [17, 52, 312, 336])]
    );
}

#[test]
fn replay_log_context() {
    assert_eq!(findings("ReplayLogContext"), vec![]);
}

#[test]
fn write_that_erases_the_data_of_a_message() {
    let workflow = "LostMessageWorkflow";
    let reason = "This write erases the data of a signal or an update that arrived before the wait.";

    assert_eq!(
        findings(workflow),
        vec![
            found_in(workflow, "$this->answer before the wait", reason, [54, 9, 1122, 1142], &["App\\Lint\\LostMessageWorkflow::ask"]),
            found(workflow, "$this->orders before the wait", reason, [23, 13, 449, 467]),
        ]
    );
}

#[test]
fn write_that_erases_no_data_of_a_message() {
    assert_eq!(findings("KeptMessageWorkflow"), vec![]);
}

#[test]
fn handler_that_the_sdk_cannot_bind() {
    let given: Vec<_> = findings("UnboundHandlerWorkflow").into_iter().map(|finding| (finding.construct, finding.line, finding.reason)).collect();
    let reason = "The SDK cannot bind a method of another object or of a parent class to the workflow, so each message fails. Give an arrow function, for example fn (string $x) => $this->saga->onCancel($x).";
    let expected = [
        ("App\\Lint\\Saga::onCancel()", 59),
        ("App\\Lint\\Saga::onCancel()", 60),
        ("App\\Lint\\SagaWorkflow::onClose()", 61),
        ("App\\Lint\\Saga::check()", 62),
        ("App\\Lint\\Saga::status()", 63),
        ("App\\Lint\\Saga::__invoke()", 64),
        ("App\\Lint\\Saga::onCancel()", 29),
    ];

    assert_eq!(given, expected.map(|(construct, line)| (construct.to_string(), line, reason.to_string())));
}

#[test]
fn exit_of_the_process() {
    let given: Vec<_> = findings("ExitWorkflow").into_iter().map(|finding| (finding.construct, finding.line, finding.reason)).collect();
    let reason = "It stops the PHP process of the worker, so the workflow task fails each time and the workflow does not go on. Throw an ApplicationFailure to fail the workflow, or return to finish it.";

    assert_eq!(given, [("exit", 17), ("exit", 20), ("die", 22)].map(|(construct, line)| (construct.to_string(), line, reason.to_string())));
}

#[test]
fn data_that_the_code_reads_before_a_lock() {
    let workflow = "StaleLockWorkflow";
    let reason = "The code reads the data before it gets the lock, and the locked code changes the data. A different call can change the data between.";
    let method = |name: &str| format!("App\\Lint\\StaleLockWorkflow::{name}");
    let stale = |construct: &str, place: [u32; 4], name: &str| Finding { chain: vec![method(name)], ..found(workflow, construct, reason, place) };

    assert_eq!(
        findings(workflow),
        vec![
            stale("$removed before the lock", [41, 9, 810, 853], "change"),
            stale("$left before the lock", [53, 9, 1166, 1190], "take"),
            stale("condition before the lock", [63, 13, 1395, 1408], "pay"),
        ]
    );
}

#[test]
fn data_that_the_locked_code_reads_again() {
    assert_eq!(findings("FreshLockWorkflow"), vec![]);
}

#[test]
fn object_that_the_locked_code_asks_again() {
    assert_eq!(findings("WalletWorkflow"), vec![]);
}

#[test]
fn value_that_continue_as_new_drops() {
    let workflow = "RestartedNumberWorkflow";
    let reason = "The run changes this value and gives it to operations. The arguments of continue-as-new do not contain it, so the next run starts again with the first value.";
    let in_run = |name: &str| found(workflow, &format!("{name} at continue-as-new"), reason, [33, 30, 930, 982]);
    let in_ship =
        |name: &str| found_in(workflow, &format!("{name} at continue-as-new"), reason, [54, 19, 1511, 1584], &["App\\Lint\\RestartedNumberWorkflow::ship"]);

    assert_eq!(findings(workflow), vec![in_run("$day"), in_run("$this->credits"), in_run("$this->parcels"), in_ship("$day"), in_ship("$this->labels")]);
}

#[test]
fn value_that_the_next_run_gets_or_does_not_need() {
    assert_eq!(findings("KeptNumberWorkflow"), vec![]);
}

#[test]
fn value_that_no_message_changes_before_a_lock() {
    assert_eq!(findings("TicketWorkflow"), vec![]);
}

#[test]
fn condition_before_and_after_a_lock() {
    assert_eq!(findings("DeskWorkflow"), vec![]);
}
