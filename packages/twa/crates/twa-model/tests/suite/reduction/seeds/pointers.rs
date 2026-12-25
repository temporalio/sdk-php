use super::finds;

#[test]
fn old_hook() {
    finds(
        "NewCancelOrder",
        "Pass",
        r#"v.on \in {"request", "abandon"} -> [v EXCEPT !.id = m[4000000 + @]]"#,
        r#"v.on \in {"request", "abandon"} -> v"#,
        "The states differ.",
    );
}

#[test]
fn old_scope_of_a_hook() {
    finds("Scopes", "Pass", r#"v.on = "scope" -> [v EXCEPT !.id = m[@]]"#, r#"v.on = "scope" -> v"#, "Attempted to apply tuple");
}

#[test]
fn old_canceller() {
    finds(
        "LateCancel",
        "Pass",
        r", !.parent = m[1000000 + @]]

Moved_object",
        r"]

Moved_object",
        "The commands differ.",
    );
}

#[test]
fn old_registry() {
    finds("PromiseHandler", "Pass", "!.registry = Moved_registry(m, @)", "!.registry = @", "The states differ.");
}

#[test]
fn old_reducer() {
    finds("LateReduce", "Pass", ", !.reducer = (IF @ = Null THEN @ ELSE Moved_value(m, @))", "", "The states differ.");
}

#[test]
fn old_promise_of_a_callback() {
    finds(
        "Races",
        "Pass",
        r#"[] v.on = "loop" -> [v EXCEPT !.promise = m[1000000 + @], !.scope = m[@]]"#,
        r#"[] v.on = "loop" -> [v EXCEPT !.scope = m[@]]"#,
        "Attempted to apply tuple",
    );
}
