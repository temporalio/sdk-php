pub mod bench;
mod sample;
pub mod script;

use crate::library::Shelf;
use bench::Bench;
use interpreter::host::{Library, Stop};
use interpreter::value::{Unknown, Value};
use sample::{Random, Sample};
use std::process::Command;

const FUNCTIONS: [&str; 38] = [
    "var_dump",
    "print_r",
    "var_export",
    "printf",
    "sprintf",
    "count",
    "strlen",
    "str_repeat",
    "strtoupper",
    "chr",
    "ord",
    "gettype",
    "is_null",
    "is_array",
    "array_key_exists",
    "array_slice",
    "array_push",
    "array_pop",
    "array_shift",
    "array_unshift",
    "reset",
    "key",
    "current",
    "range",
    "error_reporting",
    "define",
    "defined",
    "constant",
    "call_user_func",
    "call_user_func_array",
    "is_callable",
    "array_map",
    "trigger_error",
    "echo",
    "get_class",
    "func_get_args",
    "func_num_args",
    "func_get_arg",
];
const START: &str = "set_error_handler(function ($level, $message) { echo \"[$level] $message\\n\"; return true; });\n";
const MARK: &str = "\n=== ";
const MOST_SHOWN: usize = 12;

struct Case {
    function: &'static str,
    code: String,
    printed: Vec<u8>,
    unknown: Option<String>,
}

pub fn check(program: &str, count: usize) {
    let mut random = Random::new();
    for is_strict in [false, true] {
        let mut bench = Bench::new(Shelf::new(), is_strict);
        let cases: Vec<Case> =
            FUNCTIONS.into_iter().flat_map(|function| std::iter::repeat_n(function, count)).map(|function| case(&mut bench, &mut random, function)).collect();
        let head = if is_strict { "<?php declare(strict_types=1);\n" } else { "<?php\n" };
        let script =
            cases.iter().enumerate().fold(format!("{head}{START}"), |script, (index, case)| format!("{script}echo \"\\n=== {index}\\n\";\n{}\n", case.code));
        report(&cases, &printed(program, &script), is_strict);
    }
}

fn case(bench: &mut Bench, random: &mut Random, name: &'static str) -> Case {
    let samples = sample::arguments(random, name);
    let names: Vec<String> = (0..samples.len()).map(|index| format!("$a{index}")).collect();
    let setup: String = samples.iter().enumerate().map(|(index, sample)| format!("{} ", sample.setup(&names[index]))).collect();
    let call = if name == "echo" { format!("echo {}; $r = null;", names[0]) } else { format!("$r = {name}({});", names.join(", ")) };
    let shelf = Shelf::new();
    let parameters = shelf.function(name).map(|function| function.parameters.clone()).unwrap_or_default();
    let changed: Vec<usize> = (0..samples.len()).filter(|index| parameters.get(*index).is_some_and(|parameter| parameter.by_reference)).collect();
    let dumps: String = changed.iter().map(|index| format!(" var_dump({}, key((array) {}));", names[*index], names[*index])).collect();
    let code = format!(
        "unset($r, $a0, $a1, $a2, $a3, $a4); try {{ {setup}{call} var_dump($r);{dumps} }} catch (Throwable $e) {{ echo get_class($e), ': ', $e->getMessage(), \"\\n\"; }}"
    );

    let unknown = match ours(bench, name, samples, &changed) {
        Ok(()) | Err(Stop::Exit | Stop::Fatal) => None,
        Err(Stop::Thrown(message)) => {
            bench.show(&message);
            None
        }
        Err(Stop::Unknown(reason)) => Some(reason),
    };

    Case { function: name, code, printed: bench.take(), unknown }
}

fn ours(bench: &mut Bench, name: &str, samples: Vec<Sample>, changed: &[usize]) -> Result<(), Stop> {
    let mut arguments: Vec<Option<Value>> = samples.into_iter().map(|sample| Some(sample.value)).collect();
    bench.keeps_strict = name.starts_with("call_user_func");
    let result = if name == "echo" { bench.echo(&arguments[0].take().unwrap())? } else { bench.run(name, &mut arguments)? };
    bench.run("var_dump", &mut vec![Some(result)])?;
    for index in changed {
        let value =
            arguments[*index].clone().unwrap_or(Value::Unknown(std::rc::Rc::new(Unknown { line: 0, kind: String::new(), reason: "no argument".into() })));
        let array = if let Value::Array(_) = value {
            value.clone()
        } else {
            [value.clone()].into_iter().filter(|value| !value.is_null()).collect::<interpreter::value::Array>().into()
        };
        let key = bench.run("key", &mut vec![Some(array)])?;
        bench.run("var_dump", &mut vec![Some(value), Some(key)])?;
    }

    Ok(())
}

fn printed(program: &str, script: &str) -> Vec<u8> {
    let file = std::env::temp_dir().join(format!("phpt-library-{}.php", std::process::id()));
    std::fs::write(&file, script).unwrap();
    let settings = ["precision=14", "serialize_precision=-1", "display_errors=1", "html_errors=0", "error_reporting=32767", "memory_limit=1G"];
    let output = Command::new(program).arg("-n").args(settings.iter().flat_map(|setting| ["-d", setting])).arg(&file).output().unwrap();
    std::fs::remove_file(&file).unwrap();

    output.stdout
}

fn blocks(text: &[u8]) -> Vec<Vec<u8>> {
    let mut blocks = vec![];
    let mut start = 0;
    for index in 0..text.len() {
        if text[index..].starts_with(MARK.as_bytes()) {
            blocks.push(text[start..index].to_vec());
            start = index;
        }
    }
    blocks.push(text[start..].to_vec());

    blocks.into_iter().skip(1).map(|block| block.splitn(3, |byte| *byte == b'\n').nth(2).unwrap_or_default().to_vec()).collect()
}

fn report(cases: &[Case], printed: &[u8], is_strict: bool) {
    let expected = blocks(printed);
    println!("strict_types={}: {} cases, {} answers of PHP", u8::from(is_strict), cases.len(), expected.len());
    for name in FUNCTIONS {
        let of_function: Vec<_> = cases.iter().zip(&expected).filter(|(case, _)| case.function == name).collect();
        let unknown = of_function.iter().filter(|(case, _)| case.unknown.is_some()).count();
        let wrong: Vec<_> = of_function.iter().filter(|(case, expected)| case.unknown.is_none() && case.printed != **expected).collect();
        println!("{name}\t{} cases\t{} equal\t{} unknown\t{} wrong", of_function.len(), of_function.len() - unknown - wrong.len(), unknown, wrong.len());
        for (case, expected) in wrong.into_iter().take(MOST_SHOWN) {
            println!("  {}\n    PHP:  {:?}\n    ours: {:?}", case.code, String::from_utf8_lossy(expected), String::from_utf8_lossy(&case.printed));
        }
    }
}
