use super::sample::Random;
use crate::result::Outcome;
use std::path::Path;
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

const CLASSES: &str = include_str!("classes.txt");
const OBJECTS: &[&str] = &[
    "new A",
    "new B",
    "new M",
    "E::X",
    "U::One",
    "(object) ['a' => 1, '5' => [2]]",
    "function ($x, ...$y) {}",
    "new class { private $z = 1; public $y = [1.5]; }",
    "$this ?? null",
    "new C",
];
const NAMES: &[&str] = &["'A'", "'b'", "'\\\\B'", "'I'", "'J'", "'T'", "'E'", "'No'", "''", "'P'", "'self'", "'stdClass'", "'Closure'"];
const OTHERS: &[&str] = &["5", "null", "[]", "1.5", "true"];
const MEMBERS: &[&str] = &[
    "'m'",
    "'M'",
    "'secret'",
    "'half'",
    "'todo'",
    "'mine'",
    "'make'",
    "'tp'",
    "'ts'",
    "'no'",
    "''",
    "'open'",
    "'hidden'",
    "'guarded'",
    "'typed'",
    "'shared'",
    "'low'",
    "'own'",
    "'t'",
    "'next'",
    "'a'",
    "'__call'",
    "'__invoke'",
    "'5'",
];
const CALLBACKS: &[&str] = &[
    "'plain'",
    "'no'",
    "'A::make'",
    "'A::m'",
    "'A::half'",
    "'P::todo'",
    "'No::m'",
    "['A', 'make']",
    "['A', 'secret']",
    "['P', 'todo']",
    "[new A, 'm']",
    "[new A, 'half']",
    "[new A, 'mine']",
    "[new M, 'any']",
    "['M', 'any']",
    "['self', 'make']",
    "['parent', 'make']",
    "['static', 'ts']",
    "'self::make'",
    "function (...$x) { return count($x); }",
    "fn ($x = 0) => gettype($x)",
    "new A",
    "null",
    "[1, 'm']",
    "['A', 5]",
    "['A']",
    "'strlen'",
    "'Plain'",
    "plain(...)",
    "[new B, 'count']",
];
const CONSTANTS: &[&str] = &[
    "'A::K'",
    "'P::H'",
    "'I::C'",
    "'E::X'",
    "'U::One'",
    "'E::Z'",
    "'No::K'",
    "'A::NO'",
    "'self::K'",
    "'TOP'",
    "'NO'",
    "'PHP_INT_MAX'",
    "'Space\\\\NAME'",
    "'\\\\TOP'",
    "'true'",
    "'E_ALL'",
];
const FLAGS: &[&str] = &["true", "false"];
const NUMBERS: &[&str] = &["0", "1", "2", "3", "-1"];
const LEVELS: &[&str] = &["E_ALL", "E_USER_WARNING", "E_USER_NOTICE | E_DEPRECATED", "0", "E_USER_DEPRECATED"];
const VALUES: &[&str] =
    &["$p ?? 0", "[new A, 2]", "['k' => new B, 'x' => E::Y]", "[[1, 'a' => null], [U::One]]", "$GLOBALS['ring']", "'text'", "[$GLOBALS['ring']]"];

const FUNCTIONS: &[(&str, &[&[&str]], usize)] = &[
    ("var_dump({})", &[OBJECTS, VALUES], 1),
    ("print_r({})", &[OBJECTS, FLAGS], 1),
    ("print_r({})", &[VALUES], 1),
    ("var_export({})", &[OBJECTS, FLAGS], 1),
    ("var_export({})", &[VALUES], 1),
    ("count({})", &[OBJECTS], 1),
    ("gettype({})", &[OBJECTS], 1),
    ("get_class({})", &[OBJECTS], 0),
    ("get_parent_class({})", &[OBJECTS], 0),
    ("get_parent_class({})", &[NAMES], 0),
    ("get_called_class({})", &[], 0),
    ("class_exists({})", &[NAMES, FLAGS], 1),
    ("interface_exists({})", &[NAMES, FLAGS], 1),
    ("class_alias({})", &[NAMES, NAMES, FLAGS], 2),
    ("method_exists({})", &[OBJECTS, MEMBERS], 2),
    ("method_exists({})", &[NAMES, MEMBERS], 2),
    ("property_exists({})", &[OBJECTS, MEMBERS], 2),
    ("property_exists({})", &[NAMES, MEMBERS], 2),
    ("get_class_methods({})", &[OBJECTS], 1),
    ("get_class_methods({})", &[NAMES], 1),
    ("get_class_vars({})", &[NAMES], 1),
    ("get_object_vars({})", &[OBJECTS], 1),
    ("is_callable({})", &[CALLBACKS, FLAGS], 1),
    ("call_user_func({})", &[CALLBACKS, VALUES], 1),
    ("call_user_func_array({})", &[CALLBACKS, &["[]", "[1]", "[1, 'x' => 2]", "['x' => new A]"]], 2),
    ("array_map({})", &[CALLBACKS, &["[]", "[1, 2]", "['a' => 1, 'b' => new A]"], &["[3]", "['x' => 1]"]], 2),
    ("constant({})", &[CONSTANTS], 1),
    ("defined({})", &[CONSTANTS], 1),
    ("define({})", &[CONSTANTS, OBJECTS], 2),
    ("func_get_args({})", &[NUMBERS], 0),
    ("func_num_args({})", &[NUMBERS], 0),
    ("func_get_arg({})", &[NUMBERS], 1),
    ("get_defined_vars({})", &[NUMBERS], 0),
    ("array_push($r, {})", &[OBJECTS, VALUES], 1),
    ("debug_backtrace({})", &[NUMBERS, NUMBERS], 0),
    ("debug_print_backtrace({})", &[NUMBERS, NUMBERS], 0),
    ("[plain(...[1, 'x' => debug_print_backtrace()]), deep({}), 1][0]", &[OBJECTS, VALUES], 1),
    ("[set_error_handler({}), print($undefined), trigger_error('t', E_USER_WARNING), set_error_handler(null)]", &[CALLBACKS, LEVELS], 1),
    ("[set_exception_handler({}), set_exception_handler(null)]", &[CALLBACKS], 1),
    ("[spl_autoload_register({}), class_exists('Later'), class_exists('Later', false), new Later]", &[CALLBACKS, FLAGS, FLAGS], 1),
    ("trigger_error({})", &[&["new A", "'text'", "new M"], &["E_USER_ERROR", "E_USER_WARNING", "E_USER_NOTICE", "E_USER_DEPRECATED", "5"]], 1),
    ("strlen({})", &[OBJECTS], 1),
];

const PLACES: [&str; 8] = [
    "CODE",
    "function place($p, $q = 2) { CODE } place(1, 'two', [3]);",
    "class Place extends A { function run($p) { CODE } } (new Place)->run(1.5);",
    "class Place extends B { static function run($p = null) { CODE } } class Lower extends Place {} Lower::run(new B);",
    "$place = function (&$p) { CODE }; $r = [1]; $place($r);",
    "array_map(static function ($p) { CODE }, ['item']);",
    "INSIDE (new B)->inside(7, 8);",
    "function place($p) { yield $p; CODE } foreach (place(3) as $r) {}",
];

struct Script {
    call: String,
    text: String,
}

pub fn check(program: &str, count: usize) {
    let scripts = scripts(count);
    crate::result::record_panics();
    let next = AtomicUsize::new(0);
    let lines = Mutex::new(vec![]);
    let folder = std::env::temp_dir().join(format!("phpt-scripts-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let folder = folder.canonicalize().unwrap();
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().unwrap().get() {
            scope.spawn(|| {
                while let Some(script) = scripts.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let line = compared(program, &folder.join(format!("{:?}.php", std::thread::current().id())), script);
                    lines.lock().unwrap().push((script.call.clone(), line));
                }
            });
        }
    });
    std::fs::remove_dir_all(&folder).unwrap();
    report(lines.into_inner().unwrap());
}

fn scripts(count: usize) -> Vec<Script> {
    let mut random = Random::new();
    let mut scripts = vec![];
    for (call, pools, least) in FUNCTIONS {
        for _ in 0..count {
            let given = least + random.below(pools.len().max(*least) - least + 1);
            let arguments: Vec<&str> = pools.iter().take(given).map(|pool| if random.below(12) == 0 { random.one(OTHERS) } else { random.one(pool) }).collect();
            let expression = call.replace("{}", &arguments.join(", ")).replace(", )", ")");
            let code = format!("try {{ var_dump({expression}); }} catch (Throwable $e) {{ echo get_class($e), ': ', $e->getMessage(), \"\\n\"; }}");
            let place = random.one(&PLACES);
            let (inside, place) = if place.starts_with("INSIDE") { (code.as_str(), place.replace("INSIDE ", "")) } else { ("", place.replace("CODE", &code)) };
            scripts.push(Script { call: call.to_string(), text: format!("<?php\n{}\n{place}\n", CLASSES.replace("INSIDE", inside)) });
        }
    }

    scripts
}

fn compared(program: &str, file: &Path, script: &Script) -> (&'static str, String) {
    std::fs::write(file, &script.text).unwrap();
    let settings = ["precision=14", "serialize_precision=-1", "display_errors=1", "html_errors=0", "error_reporting=30719", "log_errors=0"];
    let expected = Command::new(program).arg("-n").args(settings.iter().flat_map(|setting| ["-d", setting])).arg(file).output().unwrap().stdout;
    let is_invalid = ["\nParse error", "\nFatal error"].iter().any(|start| expected.starts_with(start.as_bytes()));
    if is_invalid {
        return ("invalid", String::from_utf8_lossy(&expected).into_owned());
    }
    let last = script.text.lines().last().unwrap_or_default().to_string();
    let (code, path) = (script.text.clone().into_bytes(), file.to_string_lossy().into_owned());

    match crate::result::reported(interpreter::run, code, path) {
        Err(Outcome::Panic(text)) => ("panic", format!("{last}: {text}")),
        Err(_) => ("limit", last),
        Ok(report) => match report.unknown {
            Some(unknown) => ("unknown", format!("{}: {}", unknown.kind, unknown.reason)),
            None if without_counters(&report.printed) == without_counters(&expected) => ("equal", String::new()),
            None => ("wrong", format!("{last}\n    PHP:  {:?}\n    ours: {:?}", String::from_utf8_lossy(&expected), String::from_utf8_lossy(&report.printed))),
        },
    }
}

fn without_counters(text: &[u8]) -> String {
    let text = String::from_utf8_lossy(text);
    let mut parts = text.split(".php:");
    let first = parts.next().unwrap_or_default().to_string();

    parts.fold(first, |text, part| {
        let after_line = part.trim_start_matches(|letter: char| letter.is_ascii_digit());
        let rest = after_line.strip_prefix('$').map_or(after_line, |name| name.trim_start_matches(|letter: char| letter.is_ascii_hexdigit()));

        text + ".php:" + &part[..part.len() - after_line.len()] + rest
    })
}

fn report(lines: Vec<(String, (&'static str, String))>) {
    let mut calls: Vec<_> = FUNCTIONS.iter().map(|(call, _, _)| call).collect();
    calls.dedup();
    for call in calls {
        let of_call: Vec<_> = lines.iter().filter(|(name, _)| name == call).map(|(_, line)| line).collect();
        let number = |kind: &str| of_call.iter().filter(|(of, _)| *of == kind).count();
        println!(
            "{call}\t{} equal\t{} unknown\t{} wrong\t{} panic\t{} invalid\t{} limit",
            number("equal"),
            number("unknown"),
            number("wrong"),
            number("panic"),
            number("invalid"),
            number("limit")
        );
        for (kind, text) in of_call.iter().filter(|(kind, _)| *kind != "equal") {
            println!("  {kind}: {text}");
        }
    }
}
