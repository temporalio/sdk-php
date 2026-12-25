use crate::colour::colours;
use std::fs;
use std::path::Path;
use twa::graph::Colour;

const SOURCE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../src");

const DEPENDENCIES: [(&str, &str); 3] = [
    (
        "vendor/internal/promise/src/PromiseInterface.php",
        "<?php
namespace React\\Promise;

interface PromiseInterface
{
    public function then(?callable $onFulfilled = null, ?callable $onRejected = null): PromiseInterface;
}
",
    ),
    (
        "vendor/internal/promise/src/Promise.php",
        "<?php
namespace React\\Promise;

final class Promise implements PromiseInterface
{
    public function __construct(callable $resolver, ?callable $canceller = null) {}
    public function then(?callable $onFulfilled = null, ?callable $onRejected = null): PromiseInterface
    {
        \\error_log($this->result);
        return new Promise(fn() => $this->settled->then($onFulfilled));
    }
}
",
    ),
    (
        "vendor/psr/log/src/LoggerInterface.php",
        "<?php
namespace Psr\\Log;

interface LoggerInterface { public function info($message, array $context = []); }
",
    ),
];

const HEAD: &str = "<?php
use React\\Promise\\PromiseInterface;
use Temporal\\Client\\{ActivityClient, ClientOptions, ScheduleClient, WorkflowClient, WorkflowOptions};
use Temporal\\Client\\GRPC\\{Context, ServiceClient};
use Temporal\\{Promise, Workflow};

class Copy
{
    public function id() { return \\uniqid(); }
    public function length() { return \\strlen('x'); }
}
#[Workflow\\WorkflowInterface]
interface Child { #[Workflow\\WorkflowMethod] public function run(); }
class FileLogger implements \\Psr\\Log\\LoggerInterface
{
    public function info($message, array $context = []) { \\file_put_contents('log', $message); }
}
";

pub fn real_sdk() -> Vec<(String, String)> {
    let mut files = vec![];
    collect(Path::new(SOURCE), &mut files);
    files
}

pub fn class_of(file: &str) -> String {
    let class = file
        .strip_prefix("vendor/temporal/sdk/src/")
        .and_then(|name| name.strip_suffix(".php"));
    let class = class.expect("a file of the SDK").replace('/', "\\");
    format!("Temporal\\{class}")
}

fn collect(folder: &Path, files: &mut Vec<(String, String)>) {
    for entry in fs::read_dir(folder).expect("the source of the SDK") {
        let path = entry.expect("a file of the SDK").path();
        if path.is_dir() {
            collect(&path, files);
        } else if path.extension().is_some_and(|extension| extension == "php") {
            let name = path.strip_prefix(SOURCE).expect("a file in the source");
            let name = format!("vendor/temporal/sdk/src/{}", name.display());
            let text = fs::read_to_string(&path).expect("a text");
            files.push((name, text));
        }
    }
}

pub fn colours_with_the_sdk(parameters: &str, lines: &[String]) -> Vec<Option<Colour>> {
    let functions = lines.iter().enumerate();
    let functions =
        functions.map(|(row, line)| format!("function run{row}({parameters}) {{ {line}; }}\n"));
    let app = format!("{HEAD}{}", functions.collect::<String>());
    let sdk = real_sdk();
    let mut files: Vec<_> = sdk
        .iter()
        .map(|(name, text)| (name.as_str(), text.as_str()))
        .collect();
    files.extend(DEPENDENCIES);
    files.push(("app.php", &app));
    let names: Vec<_> = (0..lines.len()).map(|row| format!("run{row}")).collect();
    let names: Vec<_> = names.iter().map(String::as_str).collect();
    colours(&files, &names)
}

pub fn all_are(colour: Colour, parameters: &str, lines: &[&str]) {
    let lines: Vec<_> = lines.iter().map(|line| line.to_string()).collect();
    let colours = colours_with_the_sdk(parameters, &lines);
    let different = lines.iter().zip(colours);
    let different = different.filter(|(_, found)| *found != Some(colour));
    assert_eq!(different.collect::<Vec<_>>(), []);
}
