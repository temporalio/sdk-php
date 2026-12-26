use crate::text::text;
use twa::graph::FunctionId;
use twa::php::{Project, Source};
use twa::temporal::BORDERS;

const LIBRARY: &str = "<?php
function a($x = null, $y = null) {}
function b($x = null, $y = null) {}
function c($x = null, $y = null) {}
function all($x, ...$rest) {}
class Failure extends Exception {}
class Late extends Failure {}
class Node {
    public $next;
    public function go($x = null): self {}
    public function on($name) {}
    public static function make($x = null): self {}
}
class Text { public function __toString(): string { return 'x'; } }
class Items implements IteratorAggregate, ArrayAccess {
    public function getIterator(): Iterator { return new ArrayIterator([]); }
    public function offsetExists(mixed $k): bool { return true; }
    public function offsetGet(mixed $k): mixed { return 5; }
    public function offsetSet(mixed $k, mixed $v): void {}
    public function offsetUnset(mixed $k): void {}
}
enum Side { case Left; case Right; }
";

pub fn project(code: &str) -> Project {
    let source = |name: &str, text: &str| Source {
        name: name.to_string(),
        text: text.as_bytes().to_vec(),
    };
    let sources = vec![source("app.php", code), source("library.php", LIBRARY)];
    Project::read(sources, BORDERS).expect("Mago reads the project")
}

pub fn named(project: &Project, name: &str) -> FunctionId {
    let functions = project.graph.functions().iter();
    let row = functions
        .map(|function| &function.name)
        .position(|row| row == name);
    FunctionId::new(row.expect("the function is in the project"))
}

pub fn tree(name: &str, code: &str) -> String {
    let project = project(code);
    text(&project, named(&project, name))
}

pub fn run(code: &str) -> String {
    tree(
        "run",
        &format!("<?php function run($x, $y, $list) {{\n{code}\n}}\n"),
    )
}
