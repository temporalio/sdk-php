use super::finds;

#[test]
fn dropped_request() {
    finds("Races", "Pass", r"(IF n \in DOMAIN s.requests THEN {1000000 + s.requests[n]} ELSE {}) \cup ", "", "In applying the function");
}

#[test]
fn dropped_child() {
    finds(
        "DetachedChild",
        "ServerList",
        r#"CASE operation.kind = "childStart" -> operation
      []"#,
        "CASE",
        "SameFacts",
    );
}

#[test]
fn dropped_nexus_start() {
    finds("AbandonedCall", "ServerList", r#"\in {"nexus", "child"} -> {id + 1}"#, r#"\in {"nexus", "child"} -> {}"#, "The states differ.");
}

#[test]
fn dropped_timer_order() {
    finds("Races", "ServerList", r"!.overtakes = @ \cap s.live", "!.overtakes = {}", "SameBatches");
}

#[test]
fn dropped_open_operation() {
    finds("DetachedChild", "Pass", r"{4000000 + i : i \in OpenAtTheEnd(s)} \cup ", "", "SameFacts");
}
