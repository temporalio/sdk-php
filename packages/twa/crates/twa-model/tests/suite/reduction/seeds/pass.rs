use super::finds;

#[test]
fn old_object_numbers() {
    finds("Boxes", "Pass", "[v EXCEPT !.object = m[2000000 + @]]", "v", "Attempted to apply tuple");
}

#[test]
fn new_order() {
    finds("Races", "Pass", "(link - (link % 1000000) + 1)..link", "link..(link - (link % 1000000) + 999999)", "SameBatches");
}

#[test]
fn old_value_of_a_promise() {
    finds(
        "BoxPromise",
        "Pass",
        r#"[] v.status \in {"fulfilled", "rejected"} -> [v EXCEPT !.scope = m[@], !.value = (IF @ = Null THEN @ ELSE Moved_value(m, @))]"#,
        r#"[] v.status \in {"fulfilled", "rejected"} -> [v EXCEPT !.scope = m[@]]"#,
        "The states differ.",
    );
}
