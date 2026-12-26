use crate::text::text;
use crate::tree::{named, project};
use twa::graph::FunctionId;
use twa::php::Project;

const CODE: &str = "<?php
abstract class Job {
    public function run() { a(); return $this->step(); }
    abstract protected function step();
}
final class First extends Job { protected function step() { return 1; } }
final class Second extends Job { protected function step() { return 2; } }
function start($node = new Node(), $x = 5) { return $node; }
function main() { (new First())->run(); (new Second())->run(); start(); }
";

fn targets(project: &Project, function: FunctionId, site: u32) -> Vec<Vec<String>> {
    let graph = &project.graph;
    let rows = graph.calls_at(function, site).iter();
    let targets = rows.map(|row| graph.call(*row).target.functions.iter());
    let name = |function: &FunctionId| {
        let function = graph.function(*function);
        let line = function.place.as_ref().map_or(0, |place| place.line);
        format!("{}:{line}", function.name)
    };
    targets
        .map(|functions| functions.map(name).collect())
        .collect()
}

#[test]
fn one_tree_has_the_calls_of_each_class() {
    let project = project(CODE);
    let general = named(&project, "Job::run");
    let of_first = project
        .graph
        .call(project.graph.calls_at(named(&project, "main"), 0)[0]);
    let of_first = of_first.target.functions[0];
    let of_second = project
        .graph
        .call(project.graph.calls_at(named(&project, "main"), 2)[0]);
    let of_second = of_second.target.functions[0];
    let expected = "3 #0 a()\n3 #1 Job::step() on this\n3 return #1 <#1>\n";
    assert_eq!(text(&project, general), expected);
    assert_eq!(text(&project, of_first), expected);
    assert_eq!(text(&project, of_second), expected);
    assert_eq!(
        targets(&project, general, 1),
        [["First::step:6", "Second::step:7"]]
    );
    assert_eq!(targets(&project, of_first, 1), [["First::step:6"]]);
    assert_eq!(targets(&project, of_second, 1), [["Second::step:7"]]);
}

#[test]
fn a_call_without_an_argument_has_a_row_for_the_default_value() {
    let project = project(CODE);
    let main = named(&project, "main");
    let default = project.graph.call(project.graph.calls_at(main, 4)[0]);
    let default = default.target.functions[0];
    assert_eq!(targets(&project, main, 4), [["start:8"], ["start:8"]]);
    assert_eq!(
        text(&project, default),
        "8 #0 Node::__construct()\n8 return #0 <#0>\n"
    );
}
