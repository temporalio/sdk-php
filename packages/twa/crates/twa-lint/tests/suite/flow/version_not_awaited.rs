use super::lint;

#[test]
fn a_promise_that_is_compared_with_a_number_is_found() {
    let members = "#[WorkflowMethod] function run() { $version = Workflow::getVersion('intro', 1, 2);\nif ($version === 2) { yield Workflow::timer(1); } } }";

    assert_eq!(lint("version-compared", members), ["3: version with no yield Temporal\\Workflow::getVersion()"]);
}

#[test]
fn a_promise_from_a_method_is_found() {
    let members = "#[WorkflowMethod] function run() { $version = $this->version();\nif ($version > 1) { yield Workflow::timer(1); } } private function version() { return Workflow::getVersion('intro', 1, 2); } }";

    assert_eq!(lint("version-method", members), ["3: version with no yield Temporal\\Workflow::getVersion()"]);
}

#[test]
fn a_promise_from_another_class_is_found() {
    let members = "#[WorkflowMethod] function run() {\nif (Versions::intro() >= 2) { yield Workflow::timer(1); } } } class Versions { static function intro() { return Workflow::getVersion('intro', 1, 2); } }";

    assert_eq!(lint("version-class", members), ["3: version with no yield Temporal\\Workflow::getVersion()"]);
}

#[test]
fn a_promise_from_a_closure_in_a_variable_is_found() {
    let members =
        "#[WorkflowMethod] function run() { $version = fn () => Workflow::getVersion('intro', 1, 2);\nif ($version() == 2) { yield Workflow::timer(1); } } }";

    assert_eq!(lint("version-variable", members), ["3: version with no yield Temporal\\Workflow::getVersion()"]);
}

#[test]
fn a_promise_in_a_match_is_found() {
    let members = "#[WorkflowMethod] function run() { $version = Workflow::getVersion('intro', 1, 2);\nyield match ($version) { 1 => Workflow::timer(1), default => Workflow::timer(2) }; } }";

    assert_eq!(lint("version-match", members), ["3: version with no yield Temporal\\Workflow::getVersion()"]);
}

#[test]
fn a_promise_that_is_a_condition_is_found() {
    let members = "#[WorkflowMethod] function run() {\nif (Workflow::getVersion('intro', 1, 2)) { yield Workflow::timer(1); } } }";

    assert_eq!(lint("version-condition", members), ["3: version with no yield Temporal\\Workflow::getVersion()"]);
}

#[test]
fn a_promise_that_is_an_argument_of_an_activity_is_found() {
    let members =
        "#[WorkflowMethod] function run() { $version = Workflow::getVersion('intro', 1, 2);\nyield Workflow::executeActivity('play', [$version]); } }";

    assert_eq!(lint("version-argument", members), ["3: version with no yield Temporal\\Workflow::getVersion()"]);
}

#[test]
fn a_promise_that_can_be_a_number_is_possible() {
    let members = "#[WorkflowMethod] function run(bool $old) { $version = $old ? 1 : Workflow::getVersion('intro', 1, 2);\nif ($version === 2) { yield Workflow::timer(1); } } }";

    assert_eq!(lint("version-either", members), ["3: version with no yield Temporal\\Workflow::getVersion() through a value that can be different"]);
}

#[test]
fn a_version_with_yield_is_permitted() {
    let members =
        "#[WorkflowMethod] function run() { $version = yield Workflow::getVersion('intro', 1, 2); if ($version === 2) { yield Workflow::timer(1); } } }";

    assert_eq!(lint("version-yield", members), [""; 0]);
}

#[test]
fn a_promise_that_the_workflow_waits_for_later_is_permitted() {
    let members = "#[WorkflowMethod] function run() { $promise = Workflow::getVersion('intro', 1, 2); yield Workflow::timer(1); if ((yield $promise) === 2) { yield Workflow::timer(2); } } }";

    assert_eq!(lint("version-later", members), [""; 0]);
}

#[test]
fn a_promise_that_can_be_absent_is_permitted() {
    let members = "#[WorkflowMethod] function run(bool $new) { $promise = $new ? Workflow::getVersion('intro', 1, 2) : null; if ($promise !== null) { yield $promise; } if ($promise) { yield Workflow::timer(1); } } }";

    assert_eq!(lint("version-null", members), [""; 0]);
}

#[test]
fn promises_that_the_workflow_waits_for_together_are_permitted() {
    let members = "#[WorkflowMethod] function run() { [$intro, $outro] = yield Promise::all([Workflow::getVersion('intro', 1, 2), Workflow::getVersion('outro', 1, 2)]); if ($intro === $outro) { yield Workflow::timer(1); } } }";

    assert_eq!(lint("version-all", members), [""; 0]);
}
