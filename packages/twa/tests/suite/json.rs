use crate::kit::{PHP, PROJECT_LINT, twa};

#[test]
fn a_finding_has_its_rule_and_its_class_has_a_mark() {
    let answer = twa(&["lint", "--json", PHP, "App\\Lint\\DeepCallWorkflow"]);

    assert_eq!(
        answer.output,
        r#"{
  "classes": [
    {
      "class": "App\\Lint\\DeepCallWorkflow",
      "mark": "red"
    }
  ],
  "findings": [
    {
      "classes": [
        "App\\Lint\\DeepCallWorkflow"
      ],
      "rule": "clock",
      "construct": "date()",
      "reason": "wall clock",
      "message": "The time is different in a replay. Use Workflow::now().",
      "possible": false,
      "file": "workflows/Lint/Tax.php",
      "line": 11,
      "column": 16,
      "start": 132,
      "end": 136,
      "chain": [
        "App\\Lint\\DeepCallWorkflow::run",
        "App\\Lint\\Pricing::total",
        "App\\Lint\\Tax::rate"
      ]
    }
  ],
  "not_checked": [],
  "not_read": []
}
"#
    );
    assert_eq!(answer.errors, "");
    assert_eq!(answer.code, Some(1));
}

#[test]
fn a_possible_finding_names_the_unknown_value() {
    let answer = twa(&["lint", "--json", PHP, "App\\Lint\\DynamicStatic"]);

    assert_eq!(
        answer.output,
        r#"{
  "classes": [
    {
      "class": "App\\Lint\\DynamicStatic",
      "mark": "yellow"
    }
  ],
  "findings": [
    {
      "classes": [
        "App\\Lint\\DynamicStatic"
      ],
      "rule": "clock",
      "construct": "time()",
      "reason": "wall clock",
      "message": "The time is different in a replay. Use Workflow::now().",
      "possible": true,
      "file": "workflows/Lint/DynamicStatic.php",
      "line": 21,
      "column": 16,
      "start": 347,
      "end": 351,
      "chain": [
        "App\\Lint\\DynamicStatic::run",
        "App\\Lint\\DynamicStatic::read"
      ],
      "through": "a method with a name that is not known"
    }
  ],
  "not_checked": [],
  "not_read": [
    {
      "cause": "a method with a name that is not known",
      "places": [
        {
          "file": "workflows/Lint/DynamicStatic.php",
          "line": 16
        }
      ],
      "calls": []
    }
  ]
}
"#
    );
    assert_eq!(answer.errors, "");
    assert_eq!(answer.code, Some(1));
}

#[test]
fn a_call_that_was_not_read_has_its_cause_and_its_place() {
    let answer = twa(&["lint", "--json", PHP, "App\\Callables\\AbsentFunctionWorkflow"]);

    assert_eq!(
        answer.output,
        r#"{
  "classes": [
    {
      "class": "App\\Callables\\AbsentFunctionWorkflow",
      "mark": "grey"
    }
  ],
  "findings": [],
  "not_checked": [],
  "not_read": [
    {
      "cause": "the function absent",
      "places": [
        {
          "file": "workflows/Callables/AbsentFunctionWorkflow.php",
          "line": 20
        }
      ],
      "calls": []
    }
  ]
}
"#
    );
    assert_eq!(answer.errors, "");
    assert_eq!(answer.code, Some(0));
}

#[test]
fn a_class_that_was_not_checked_has_its_message() {
    let answer = twa(&["lint", "--json", PROJECT_LINT, "Example\\EmptyWorkflow"]);

    assert_eq!(
        answer.output,
        r#"{
  "classes": [],
  "findings": [],
  "not_checked": [
    {
      "class": "Example\\EmptyWorkflow",
      "file": "src/EmptyWorkflow.php",
      "line": 10,
      "message": "The class Example\\EmptyWorkflow is not checked: it has the workflow attribute and no workflow method."
    }
  ],
  "not_read": []
}
"#
    );
    assert_eq!(
        answer.errors,
        "src/EmptyWorkflow.php:10: The class Example\\EmptyWorkflow is not checked: it has the workflow attribute and no workflow method.\n"
    );
    assert_eq!(answer.code, Some(2));
}
