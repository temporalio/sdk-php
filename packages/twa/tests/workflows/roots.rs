use twa::php::{Project, Source};
use twa::temporal::{BORDERS, workflows};

fn roots(code: &str) -> (usize, Vec<String>) {
    let source = Source {
        name: "app.php".to_string(),
        text: format!("<?php\nuse Temporal\\Workflow;\n{code}").into_bytes(),
    };
    let project = Project::read(vec![source], BORDERS).expect("Mago reads the project");
    let workflows = workflows(&project);
    let roots = workflows.roots.keys();
    let names = roots.map(|root| project.graph.function(*root).name.clone());
    (workflows.count, names.collect())
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

#[test]
fn each_handler_and_the_constructor_is_a_root() {
    let code = "
#[Workflow\\WorkflowInterface]
class Order {
    public function __construct() {}
    #[Workflow\\WorkflowMethod] public function run() {}
    #[Workflow\\SignalMethod] public function add() {}
    #[Workflow\\QueryMethod] public function show() {}
    #[Workflow\\UpdateMethod] public function change() {}
    #[Workflow\\UpdateValidatorMethod(forUpdate: 'change')] public function validate() {}
    public function other() {}
}
";
    let expected = names(&[
        "Order::__construct",
        "Order::run",
        "Order::add",
        "Order::show",
        "Order::change",
        "Order::validate",
    ]);
    assert_eq!(roots(code), (1, expected));
}

#[test]
fn the_attributes_of_an_interface_belong_to_its_class() {
    let code = "
#[Workflow\\WorkflowInterface]
interface Order { #[Workflow\\WorkflowMethod] public function run(); }
class FastOrder implements Order { public function run() {} }
abstract class SlowOrder implements Order { public function run() {} }
";
    assert_eq!(roots(code), (1, names(&["FastOrder::run"])));
}

#[test]
fn two_workflows_share_the_method_of_their_parent() {
    let code = "
#[Workflow\\WorkflowInterface]
abstract class Order {
    #[Workflow\\WorkflowMethod] public function run() { $this->step(); }
    #[Workflow\\SignalMethod] abstract public function step();
}
class FastOrder extends Order { public function step() {} }
class SlowOrder extends Order { public function step() {} }
";
    let expected = names(&["Order::run", "FastOrder::step", "SlowOrder::step"]);
    assert_eq!(roots(code), (2, expected));
}

#[test]
fn a_trait_gives_its_handlers() {
    let code = "
trait Runs { #[Workflow\\WorkflowMethod] public function run() {} }
#[Workflow\\WorkflowInterface]
class Order { use Runs; }
";
    assert_eq!(roots(code), (1, names(&["Runs::run"])));
}

#[test]
fn a_class_without_a_workflow_method_is_not_a_workflow() {
    let code = "
#[Workflow\\WorkflowInterface]
class Order { public function run() {} #[Workflow\\SignalMethod] public function add() {} }
class Other { #[Workflow\\WorkflowMethod] public function run() {} }
#[Workflow\\WorkflowInterface]
class Hidden { #[Workflow\\WorkflowMethod] protected function run() {} }
";
    assert_eq!(roots(code), (0, vec![]));
}
