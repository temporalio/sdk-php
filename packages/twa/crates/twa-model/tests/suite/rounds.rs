use crate::small::model;

const GRAPH: &str = "0: coroutine rounds [count, done] takes s0
  b0
    1: store s1 0
    1: jump b1
  b1
    2: r0 = other s1
    2: branch r0 b2 b4
  b2
    3: r1 = less s1, 3
    3: branch r1 b3 b1
  b3
    4: r2 = add s1, 1
    4: store s1 r2
    4: r3 = list
    4: r4 = list
    4: r5 = Temporal\\Workflow::executeActivity \"work\", r3, false, 0, r4
    4: r6 = suspend r5 b1
  b4
    5: return s1
";

const CHECKS: &str = "ThreeWaits == state.status = \"completed\" => state.result /= 3

ACut == state.cut = {}
";

#[test]
fn a_wait_starts_the_count_of_rounds_again() {
    assert_eq!(model("rounds-wait", GRAPH, "0", CHECKS).verdict("ThreeWaits"), "invariant");
}

#[test]
fn rounds_without_a_wait_stop() {
    assert_eq!(model("rounds-cut", GRAPH, "0", CHECKS).verdict("ACut"), "invariant");
}
