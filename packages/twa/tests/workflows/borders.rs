use twa::graph::Colour::{self, Green, PossiblyRed, Red};
use twa::graph::spread;
use twa::php::{Project, Source};
use twa::temporal::BORDERS;

use crate::sdk::SDK;

const ACTIVITIES: &str = "
#[Temporal\\Activity\\ActivityInterface]
interface Clock { public function now(): int; }
class SystemClock implements Clock { public function now(): int { return time(); } }
#[Temporal\\Activity\\LocalActivityInterface]
interface LocalClock { public function now(): int; }
class SystemLocalClock implements LocalClock { public function now(): int { return time(); } }
";

fn colour_of_run(code: &str) -> Option<Colour> {
    let app = format!("<?php\nuse Temporal\\Workflow;\n{ACTIVITIES}\n{code}");
    let sources = [SDK, ("app.php", &app)].map(|(name, text)| Source {
        name: name.to_string(),
        text: text.as_bytes().to_vec(),
    });
    let project = Project::read(sources.into(), BORDERS).expect("Mago reads the project");
    let infected = ["time", "uniqid"].map(|name| project.find(name).expect("a function"));
    let run = project.find("run").or(project.find("Order::run"))?;
    Some(spread(&project.graph, &infected).colour(run))
}

#[test]
fn an_activity_does_not_run_in_the_workflow() {
    let code = "function run(Clock $clock) { return $clock->now(); }";
    assert_eq!(colour_of_run(code), Some(Green));
}

#[test]
fn a_local_activity_does_not_run_in_the_workflow() {
    let code = "function run(LocalClock $clock) { return $clock->now(); }";
    assert_eq!(colour_of_run(code), Some(Green));
}

#[test]
fn a_class_that_implements_an_activity_runs_directly() {
    let code = "function run() { $clock = new SystemClock(); return $clock->now(); }";
    assert_eq!(colour_of_run(code), Some(Red));
}

#[test]
fn an_activity_or_a_class_is_not_a_proof() {
    let code = "function run(Clock|DirectClock $clock) { return $clock->now(); }
class DirectClock { public function now(): int { return time(); } }";
    assert_eq!(colour_of_run(code), Some(PossiblyRed));
}

#[test]
fn a_different_workflow_does_not_run_in_the_workflow() {
    let code = "function run(Child $child) { return $child->start(); }
#[Workflow\\WorkflowInterface]
class Child { #[Workflow\\WorkflowMethod] public function start(): int { return time(); } }";
    assert_eq!(colour_of_run(code), Some(Green));
}

#[test]
fn a_method_of_this_workflow_runs_directly() {
    let code = "
#[Workflow\\WorkflowInterface]
class Order {
    #[Workflow\\WorkflowMethod] public function run() { return $this->step(); }
    private function step() { return time(); }
}";
    assert_eq!(colour_of_run(code), Some(Red));
}

#[test]
fn a_function_of_the_sdk_is_clean() {
    let code = "function run(object $x) { Workflow::log($x); return Workflow::now(); }";
    assert_eq!(colour_of_run(code), Some(Green));
}

#[test]
fn the_sdk_calls_the_given_function() {
    let code = "function run() { return Workflow::async(fn() => time()); }";
    assert_eq!(colour_of_run(code), Some(Red));
}

#[test]
fn the_sdk_calls_each_given_condition() {
    let code = "function run() { return Workflow::await(5, fn() => time() > 5); }";
    assert_eq!(colour_of_run(code), Some(Red));
}

#[test]
fn a_side_effect_is_clean() {
    let code = "function run() { return Workflow::sideEffect(fn() => time()); }";
    assert_eq!(colour_of_run(code), Some(Green));
}
