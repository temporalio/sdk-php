use super::lint;

#[test]
fn a_count_that_the_workflow_reads_is_found() {
    let members = "private $requests = 0; #[WorkflowMethod] function run() { yield Workflow::timer(1); return $this->requests; } #[UpdateMethod] function change(string $dish) { return $dish; }\n#[Workflow\\UpdateValidatorMethod(forUpdate: 'change')] function check(string $dish) { $this->requests++; } }";

    assert_eq!(lint("validator-state-count", members), ["3: state in a validator $this->requests"]);
}

#[test]
fn a_write_in_a_method_that_the_validator_calls_is_found() {
    let members = "private $last; #[WorkflowMethod] function run() { yield Workflow::timer(1); return $this->last; } #[UpdateMethod] function change(string $dish) { return $dish; } #[Workflow\\UpdateValidatorMethod(forUpdate: 'change')] function check(string $dish) { $this->keep($dish); }\nprivate function keep(string $dish) { $this->last = $dish; } }";

    assert_eq!(lint("validator-state-method", members), ["3: state in a validator $this->last"]);
}

#[test]
fn a_write_in_another_class_that_the_validator_calls_is_found() {
    let members = "private $menu; #[WorkflowMethod] function run() { $this->menu = new Menu(); yield Workflow::timer(1); return $this->menu->last; } #[UpdateMethod] function change(string $dish) { return $dish; } #[Workflow\\UpdateValidatorMethod(forUpdate: 'change')] function check(string $dish) { $this->menu->keep($dish); } }\nclass Menu { public $last; function keep(string $dish) { $this->last = $dish; } }";

    assert_eq!(lint("validator-state-class", members), ["3: state in a validator $this->last"]);
}

#[test]
fn a_method_that_writes_only_for_the_update_is_permitted() {
    let members = "private $dishes = ['a', 'b']; #[WorkflowMethod] function run() { yield Workflow::timer(1); return $this->dishes; } #[UpdateMethod] function change(int $dish) { return $this->take($dish, true); } #[Workflow\\UpdateValidatorMethod(forUpdate: 'change')] function check(int $dish) { $this->take($dish); } private function take(int $dish, bool $remove = false) { $taken = $this->dishes[$dish]; if ($remove) { unset($this->dishes[$dish]); } return $taken; } }";

    assert_eq!(lint("validator-state-flag", members), [""; 0]);
}

#[test]
fn a_registered_validator_that_writes_is_found() {
    let members = "private $last; #[WorkflowMethod] function run() { Workflow::registerUpdate('change', fn (string $dish) => $dish, function (string $dish) {\n$this->last = $dish; }); yield Workflow::timer(1); return $this->last; } }";

    assert_eq!(lint("validator-state-registered", members), ["3: state in a validator $this->last"]);
}

#[test]
fn a_registered_validator_in_a_variable_that_writes_is_found() {
    let members = "private $last; #[WorkflowMethod] function run() { $check = function (string $dish) {\n$this->last = $dish; }; Workflow::registerUpdate('change', fn (string $dish) => $dish, $check); yield Workflow::timer(1); return $this->last; } }";

    assert_eq!(lint("validator-state-variable", members), ["3: state in a validator $this->last"]);
}

#[test]
fn a_registered_update_that_writes_is_permitted() {
    let members = "private $last; #[WorkflowMethod] function run() { Workflow::registerUpdate('change', function (string $dish) { $this->last = $dish; }, function (string $dish) { if ($dish === $this->last) { throw new \\InvalidArgumentException('same'); } }); yield Workflow::timer(1); return $this->last; } }";

    assert_eq!(lint("validator-state-update", members), [""; 0]);
}

#[test]
fn a_validator_that_only_reads_is_permitted() {
    let members = "private $last; #[WorkflowMethod] function run() { yield Workflow::timer(1); return $this->last; } #[UpdateMethod] function change(string $dish) { $this->last = $dish; return $dish; } #[Workflow\\UpdateValidatorMethod(forUpdate: 'change')] function check(string $dish) { if ($dish === $this->last) { throw new \\InvalidArgumentException('same'); } } }";

    assert_eq!(lint("validator-state-reads", members), [""; 0]);
}
