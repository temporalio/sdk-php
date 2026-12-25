use super::kit::small;

fn finishes(class: &str) -> String {
    small(class, "finishes").reduced().files.verdict("StandardFinishes")
}

#[test]
fn a_failure_together_with_a_message_is_no_way_out() {
    assert_eq!(finishes("Offers"), "liveness");
}

#[test]
fn an_endless_loop_is_a_violation() {
    assert_eq!(finishes("Endless"), "liveness");
}
