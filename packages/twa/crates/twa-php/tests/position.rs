use twa_php::position::{Position, position};

fn text<'a>(source: &'a str, line: u32, construct: &str) -> (u32, &'a str) {
    let Position { column, start, end } = position(source.as_bytes(), line, construct);

    (column, &source[start as usize..end as usize])
}

#[test]
fn two_functions_in_one_line_have_their_own_places() {
    let source = "<?php\n$a = [time(), \\rand()];\n";

    assert_eq!(text(source, 2, "time()"), (7, "time"));
    assert_eq!(text(source, 2, "rand()"), (15, "\\rand"));
}

#[test]
fn method_and_new_object_have_the_whole_expression() {
    let source = "<?php\n$a = [Uuid::v4(), new \\DateTime()];\n";

    assert_eq!(text(source, 2, "Ramsey\\Uuid::v4()"), (7, "Uuid::v4()"));
    assert_eq!(text(source, 2, "new DateTime()"), (19, "new \\DateTime()"));
}

#[test]
fn name_of_a_callback_in_a_text() {
    assert_eq!(text("<?php\nusort($a, 'rand');\n", 2, "rand()"), (11, "'rand'"));
}

#[test]
fn value_before_a_wait_has_the_place_of_the_property() {
    assert_eq!(text("<?php\n  $this->orders = [];\n", 2, "$this->orders before the wait"), (3, "$this->orders"));
}

#[test]
fn construct_of_a_package_has_the_place_of_the_call() {
    assert_eq!(text("<?php\n$a = 1 + tr($b);\n", 2, "microtime() in tr()"), (10, "tr"));
}

#[test]
fn construct_that_the_line_does_not_name_has_the_place_of_the_line() {
    assert_eq!(text("<?php\n  $this->mails->send();\n", 2, "Temporal\\Workflow::executeActivity()"), (3, "$this->mails->send()"));
}
