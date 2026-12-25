use super::{case, find, finds};

#[test]
fn dropped_handler() {
    finds("LostHandler", "SchedulerList", r" \cup RunningHandlers(s)", "", "SameFacts");
}

#[test]
fn dropped_await() {
    finds("DroppedAwait", "Pass", ", 1000000 + s.awaits[i0].promise}", "}", "In applying the function");
}

#[test]
fn dropped_registry() {
    finds("PromiseHandler", "Pass", r#" \cup (IF "registry" \in DOMAIN s THEN Links_registry(s.registry) ELSE {})"#, "", "In applying the function");
}

#[test]
fn dropped_abandoned() {
    let case = case("AbandonedNote");
    case.change("Model", "OwnState == <<>>", r#"OwnState == [abandoned |-> [handlers |-> {<<"signal", "note">>}, scopes |-> {}]]"#);
    find(&case, "Pass", r"{i0 : i0 \in s.abandoned.scopes}", "{}", "In applying the function");
}

#[test]
fn dropped_final_await() {
    finds("DroppedAwait", "SchedulerList", "!.awaits = EndedAwaits(s)", "!.awaits = <<>>", "SameFacts");
}

#[test]
fn dropped_late_callback() {
    finds("LateRace", "SchedulerList", r"i \notin late \/ IsFirst(i)", r"i \notin late", "The states differ.");
}

#[test]
fn dropped_spent_hook() {
    finds(
        "TwoAwaits",
        "SchedulerList",
        r"    /\ \A i \in DOMAIN s.awaits : s.awaits[i].promise /= hook.id
",
        "",
        "The states differ.",
    );
}
