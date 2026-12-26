use crate::folder::Folder;
use crate::real_sdk::real_sdk;
use std::path::Path;
use twa::graph::Reason;
use twa::model::Answer;
use twa::orders::{Order, orders};
use twa::php::{Project, sources};
use twa::temporal::BORDERS;

pub const PROGRAM: &str = env!("CARGO_BIN_EXE_twa");

const HEAD: &str = "<?php
namespace App;

use Temporal\\{Promise, Workflow};
use Temporal\\Exception\\Failure\\{ActivityFailure, CanceledFailure, ChildWorkflowFailure};
use Temporal\\Workflow\\{HandlerUnfinishedPolicy, Mutex, Saga, SignalMethod, UpdateMethod};
use Temporal\\Workflow\\{WorkflowInterface, WorkflowMethod};

#[\\Temporal\\Activity\\ActivityInterface]
interface Checks
{
    public function inspect();
    public function note();
    public function close();
}

#[WorkflowInterface]
interface Report
{
    #[WorkflowMethod]
    public function run();
    #[SignalMethod]
    public function stop();
}

interface Work
{
    public function finish($job);
}

class Wait implements Work
{
    public function finish($job) { yield $job; }
}

class Leave implements Work
{
    public function finish($job) { yield Workflow::timer(5); }
}

class NoPaper extends \\DomainException {}
class NoInk extends \\DomainException {}
";

const CONSTRUCTOR: &str = "
    private $checks;
    private $child;
    private ?string $answer = null;
    private int $running = 0;
    private array $jobs = [];

    public function __construct()
    {
        $this->checks = Workflow::newActivityStub(Checks::class);
        $this->child = Workflow::newChildWorkflowStub(Report::class);
    }
";

pub struct Case {
    pub code: &'static str,
    pub answer: &'static str,
}

pub fn run(code: &str) -> String {
    format!("    #[WorkflowMethod]\n    public function run()\n    {{\n{code}\n    }}\n")
}

pub fn check_steps(cases: &[Case]) {
    let codes = cases.iter().map(|case| run(case.code));
    check(cases, codes.collect());
}

pub fn check_classes(cases: &[Case]) {
    let codes = cases.iter().map(|case| case.code.to_string());
    check(cases, codes.collect());
}

fn check(cases: &[Case], codes: Vec<String>) {
    let classes = codes.iter().enumerate();
    let classes = classes.map(|(number, code)| {
        format!("#[WorkflowInterface]\nclass Case{number}\n{{{CONSTRUCTOR}{code}}}\n")
    });
    let text = format!("{HEAD}{}", classes.collect::<String>());
    let found = answers(&[("app.php", &text)]);
    let answers = cases.iter().enumerate().map(|(number, case)| {
        let name = format!("App\\Case{number}::run");
        let answer = found.iter().find(|(workflow, _)| *workflow == name);
        let answer = answer.map_or("no workflow", |(_, answer)| answer.as_str());
        (case.code, answer, case.answer)
    });
    let different = answers.filter(|(_, answer, expected)| answer != expected);
    assert_eq!(different.collect::<Vec<_>>(), []);
}

pub fn folder(files: &[(&str, &str)]) -> Folder {
    let folder = Folder::with(files);
    for (name, text) in real_sdk() {
        folder.write(&name, &text);
    }
    folder
}

fn answers(files: &[(&str, &str)]) -> Vec<(String, String)> {
    let folder = folder(files);
    let sources = sources(folder.path()).expect("the sources");
    let project = Project::read(sources, BORDERS).expect("a project");
    let orders = orders(&project, Path::new(PROGRAM)).expect("the orders");
    let orders = orders.iter();
    orders
        .map(|order| (order.name.to_string(), words(order)))
        .collect()
}

fn words(order: &Order) -> String {
    let names = ["lost", "handler", "cleanup"];
    let answers = order.answers().into_iter().zip(names);
    let answers = answers.filter_map(|(answer, name)| match answer {
        Answer::None => None,
        Answer::Possible(_) => Some(format!("maybe {name}")),
        Answer::Certain(_) => Some(name.to_string()),
        Answer::TooLarge => Some(format!("too large for {name}")),
    });
    let reasons: Vec<Reason> = order
        .model
        .not_known
        .iter()
        .map(|(_, reason)| *reason)
        .collect();
    let words: Vec<_> = answers
        .chain(reasons.into_iter().map(str::to_string))
        .collect();
    if words.is_empty() {
        "green".to_string()
    } else {
        words.join(", ")
    }
}
