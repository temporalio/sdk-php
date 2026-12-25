use crate::small::model;

const AGREE: &str = "AnswersAgree == state.status = \"completed\" => state.result[1] = state.result[2]\n";

const ACTIVITY: &str = "2: r1 = list
    2: r2 = list
    2: r3 = Temporal\\Workflow::executeActivity \"work\", r1, false, 0, r2";

fn asked_twice(change: &str, second: &str) -> String {
    format!(
        "0: coroutine asked [flag, first] takes s0
  b0
    1: store s1 false
    1: branch s0 b1 b2
  b1
    2: store s1 true
    2: jump b2
  b2
    {ACTIVITY}
    2: r4 = suspend r3 b3
  b3
{change}    3: {second}
  b4
    4: r5 = list s1, true
    4: return r5
  b5
    5: r6 = list s1, false
    5: return r6
"
    )
}

fn asked_field_twice(closure: &str) -> String {
    format!(
        "0: coroutine asked [flag, first, box] takes s0
  b0
    1: store s1 false
    1: r7 = new object Box flag: s0
    1: store s2 r7
    1: r8 = new closure f1 s2
    1: r9 = Temporal\\Workflow::async r8
    1: r10 = load s2.\"flag\" value
    1: branch r10 b1 b2
  b1
    2: store s1 true
    2: jump b2
  b2
    {ACTIVITY}
    2: r4 = suspend r3 b3
  b3
    3: r11 = load s2.\"flag\" value
    3: branch r11 b4 b5
  b4
    4: r5 = list s1, true
    4: return r5
  b5
    5: r6 = list s1, false
    5: return r6

1: coroutine closure [box] keeps s0
  b0
    {ACTIVITY}
    2: r4 = suspend r3 b1
  b1
{closure}    3: return absent
"
    )
}

#[test]
fn an_unknown_value_keeps_its_answer_over_a_wait() {
    let model = model("answers-kept", &asked_twice("", "branch s0 b4 b5"), "Opaque", AGREE);

    assert_eq!(model.verdict("AnswersAgree"), "ok");
}

#[test]
fn an_opposite_question_keeps_the_answer() {
    let second = "r7 = not s0\n    3: branch r7 b5 b4";
    let model = model("answers-opposite", &asked_twice("", second), "Opaque", AGREE);

    assert_eq!(model.verdict("AnswersAgree"), "ok");
}

#[test]
fn a_new_value_of_the_variable_gets_a_new_answer() {
    let change = "    3: r8 = other s1\n    3: store s0 r8\n";
    let model = model("answers-changed", &asked_twice(change, "branch s0 b4 b5"), "Opaque", AGREE);

    assert_eq!(model.verdict("AnswersAgree"), "invariant");
}

#[test]
fn a_field_that_no_routine_writes_keeps_its_answer() {
    let model = model("answers-field", &asked_field_twice(""), "Opaque", AGREE);

    assert_eq!(model.verdict("AnswersAgree"), "ok");
}

#[test]
fn a_field_that_a_different_routine_writes_gets_a_new_answer() {
    let closure = "    3: r5 = other true\n    3: store s0.\"flag\" r5\n";
    let model = model("answers-shared-field", &asked_field_twice(closure), "Opaque", AGREE);

    assert_eq!(model.verdict("AnswersAgree"), "invariant");
}

fn asked_twice_through(row: &str) -> String {
    let graph = asked_twice("", &format!("r7 = {row} s0\n    3: branch r7 b4 b5"));

    graph.replace("1: branch s0 b1 b2", &format!("1: r9 = {row} s0\n    1: branch r9 b1 b2"))
}

#[test]
fn a_question_through_a_row_that_a_setting_changes_gets_a_new_answer() {
    let [steady, unsteady] = ["steady", "unsteady"].map(|row| model(&format!("answers-{row}"), &asked_twice_through(row), "Opaque", AGREE));

    assert_eq!(steady.verdict("AnswersAgree"), "ok");
    assert_eq!(unsteady.verdict("AnswersAgree"), "invariant");
}
