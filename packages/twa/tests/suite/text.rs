use crate::kit::{PHP, PROJECT_LINT, twa};

const NO_WORKFLOW_METHOD: &str =
    "src/EmptyWorkflow.php:10: The class Example\\EmptyWorkflow is not checked: it has the workflow attribute and no workflow method.\n";

#[test]
fn a_certain_finding_is_red_with_the_tree_of_the_calls() {
    let answer = twa(&["lint", PHP, "App\\Lint\\DeepCallWorkflow"]);

    assert_eq!(
        answer.output,
        "\
red    App\\Lint\\DeepCallWorkflow
  workflows/Lint/Tax.php:11  clock  date()
    App\\Lint\\DeepCallWorkflow::run
      App\\Lint\\Pricing::total
        App\\Lint\\Tax::rate
          date()
    The time is different in a replay. Use Workflow::now().

Classes: 1 red, 0 yellow, 0 grey, 0 green. Not checked: 0. Findings: 1. Calls that were not read: 0.
"
    );
    assert_eq!(answer.errors, "");
    assert_eq!(answer.code, Some(1));
}

#[test]
fn a_possible_finding_is_yellow_and_names_the_unknown_value() {
    let answer = twa(&["lint", PHP, "App\\Lint\\DynamicStatic"]);

    assert_eq!(
        answer.output,
        "\
yellow App\\Lint\\DynamicStatic
  workflows/Lint/DynamicStatic.php:21  clock  time()  possible: a method with a name that is not known
    App\\Lint\\DynamicStatic::run
      App\\Lint\\DynamicStatic::read
        time()
    The time is different in a replay. Use Workflow::now().
  workflows/Lint/DynamicStatic.php:16  not read  a method with a name that is not known

Classes: 0 red, 1 yellow, 0 grey, 0 green. Not checked: 0. Findings: 1. Calls that were not read: 1. The findings do not contain an effect of these calls.
"
    );
    assert_eq!(answer.errors, "");
    assert_eq!(answer.code, Some(1));
}

#[test]
fn a_call_that_was_not_read_is_grey_with_its_place() {
    let answer = twa(&["lint", PHP, "App\\Callables\\AbsentFunctionWorkflow"]);

    assert_eq!(
        answer.output,
        "\
grey   App\\Callables\\AbsentFunctionWorkflow
  workflows/Callables/AbsentFunctionWorkflow.php:20  not read  the function absent

Classes: 0 red, 0 yellow, 1 grey, 0 green. Not checked: 0. Findings: 0. Calls that were not read: 1. The findings do not contain an effect of these calls.
"
    );
    assert_eq!(answer.errors, "");
    assert_eq!(answer.code, Some(0));
}

#[test]
fn a_class_with_no_finding_is_green() {
    let answer = twa(&["lint", PHP, "App\\Lint\\CleanWorkflow"]);

    assert_eq!(
        answer.output,
        "\
green  App\\Lint\\CleanWorkflow

Classes: 0 red, 0 yellow, 0 grey, 1 green. Not checked: 0. Findings: 0. Calls that were not read: 0.
"
    );
    assert_eq!(answer.errors, "");
    assert_eq!(answer.code, Some(0));
}

#[test]
fn a_finding_of_two_classes_is_below_each_class_and_counts_one_time() {
    let answer = twa(&["lint", PROJECT_LINT]);

    assert_eq!(
        answer.output,
        "\
red    Example\\FirstWorkflow
  src/Clock.php:11  clock  time()
    Example\\FirstWorkflow::run
      Example\\Clock::now
        time()
    The time is different in a replay. Use Workflow::now().
  src/FirstWorkflow.php:16  random  random_int()
    Example\\FirstWorkflow::run
      random_int()
    The value is different in a replay. Use Workflow::uuid7() or Workflow::sideEffect().
  src/FirstWorkflow.php:16  random  rand()
    Example\\FirstWorkflow::run
      rand()
    The value is different in a replay. Use Workflow::uuid7() or Workflow::sideEffect().
red    Example\\SecondWorkflow
  src/Clock.php:11  clock  time()
    Example\\SecondWorkflow::run
      Example\\Clock::now
        time()
    The time is different in a replay. Use Workflow::now().
  src/SecondWorkflow.php:16  random  random_int()
    Example\\SecondWorkflow::run
      random_int()
    The value is different in a replay. Use Workflow::uuid7() or Workflow::sideEffect().
  src/SecondWorkflow.php:16  random  rand()
    Example\\SecondWorkflow::run
      rand()
    The value is different in a replay. Use Workflow::uuid7() or Workflow::sideEffect().

Classes: 2 red, 0 yellow, 0 grey, 0 green. Not checked: 1. Findings: 5. Calls that were not read: 0.
"
    );
    assert_eq!(answer.errors, NO_WORKFLOW_METHOD);
    assert_eq!(answer.code, Some(2));
}
