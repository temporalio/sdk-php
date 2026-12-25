use super::lint;

#[test]
fn a_closure_that_always_throws_is_certain() {
    let members = "#[WorkflowMethod] function run() { yield Workflow::sideEffect(function () {\nthrow new \\RuntimeException('empty'); }); } }";

    assert_eq!(lint("side-failure-always", members), ["3: failure in a side effect throw RuntimeException"]);
}

#[test]
fn a_throw_after_a_condition_is_possible() {
    let members = "#[WorkflowMethod] function run() { yield Workflow::sideEffect(function () { $level = random_int(0, 9); if ($level < 3) {\nthrow new \\RuntimeException('low'); } return $level; }); } }";

    assert_eq!(lint("side-failure-condition", members), ["3: failure in a side effect throw RuntimeException through a condition that is not known"]);
}

#[test]
fn a_different_error_from_a_catch_is_possible() {
    let members = "#[WorkflowMethod] function run() { yield Workflow::sideEffect(function () { try { return file_get_contents('/tmp/a'); } catch (\\Throwable $error) {\nthrow new \\LogicException('no level', 0, $error); } }); } }";

    assert_eq!(lint("side-failure-changed", members), ["3: failure in a side effect throw LogicException through a condition that is not known"]);
}

#[test]
fn a_method_that_throws_for_the_closure_is_found() {
    let members = "#[WorkflowMethod] function run() { yield Workflow::sideEffect(fn () => $this->level()); }\nprivate function level() { throw new \\RuntimeException('low'); } }";

    assert_eq!(lint("side-failure-method", members), ["3: failure in a side effect throw RuntimeException"]);
}

#[test]
fn a_static_method_of_another_class_that_throws_for_the_closure_is_found() {
    let members = "#[WorkflowMethod] function run() { yield Workflow::sideEffect(fn () => Battery::level()); } } class Battery { static function level() { $level = random_int(0, 9); if ($level < 3) {\nthrow new \\RuntimeException('low'); } return $level; } }";

    assert_eq!(lint("side-failure-class", members), ["3: failure in a side effect throw RuntimeException through a condition that is not known"]);
}

#[test]
fn a_closure_in_a_variable_that_throws_is_found() {
    let members = "#[WorkflowMethod] function run() { $level = function () {\nthrow new \\LogicException('low'); }; yield Workflow::sideEffect($level); } }";

    assert_eq!(lint("side-failure-variable", members), ["3: failure in a side effect throw LogicException"]);
}

#[test]
fn a_failure_that_the_closure_throws_again_is_found_at_the_first_throw() {
    let members = "#[WorkflowMethod] function run() { yield Workflow::sideEffect(function () { try {\nthrow new \\RuntimeException('low'); } finally { $done = true; } }); } }";

    assert_eq!(lint("side-failure-again", members), ["3: failure in a side effect throw RuntimeException"]);
}

#[test]
fn a_catch_of_a_different_class_does_not_stop_the_failure() {
    let members = "#[WorkflowMethod] function run() { yield Workflow::sideEffect(function () { try {\nthrow new \\RuntimeException('low'); } catch (\\LogicException) { return 1; } }); } }";

    assert_eq!(lint("side-failure-other-catch", members), ["3: failure in a side effect throw RuntimeException through a condition that is not known"]);
}

#[test]
fn a_failure_that_the_closure_catches_is_permitted() {
    let members = "#[WorkflowMethod] function run() { yield Workflow::sideEffect(function () { try { return $this->level(); } catch (\\RuntimeException) { return null; } }); } private function level() { throw new \\UnexpectedValueException('low'); } }";

    assert_eq!(lint("side-failure-caught", members), [""; 0]);
}

#[test]
fn a_failure_that_a_method_catches_is_permitted() {
    let members = "#[WorkflowMethod] function run() { yield Workflow::sideEffect(fn () => $this->level()); } private function level() { try { throw new \\RuntimeException('low'); } catch (\\Throwable) { return 0; } } }";

    assert_eq!(lint("side-failure-inside", members), [""; 0]);
}

#[test]
fn a_call_that_can_throw_is_permitted() {
    let members = "#[WorkflowMethod] function run() { return yield Workflow::sideEffect(fn () => json_decode((string) file_get_contents('/tmp/a'), flags: JSON_THROW_ON_ERROR)); } }";

    assert_eq!(lint("side-failure-call", members), [""; 0]);
}

#[test]
fn a_throw_after_the_side_effect_is_permitted() {
    let members = "#[WorkflowMethod] function run() { $level = yield Workflow::sideEffect(fn () => random_int(0, 9)); if ($level < 3) { throw new \\RuntimeException('low'); } } }";

    assert_eq!(lint("side-failure-after", members), [""; 0]);
}
