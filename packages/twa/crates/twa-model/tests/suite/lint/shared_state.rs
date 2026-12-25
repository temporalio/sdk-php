use super::lint;

#[test]
fn a_static_property_is_shared() {
    let members = "private static int $count = 0; #[WorkflowMethod] function run() {\nreturn self::$count++; } }";

    assert_eq!(lint("static-property", members), ["3: shared state Greetings\\Flow\\Flow::$count"]);
}
