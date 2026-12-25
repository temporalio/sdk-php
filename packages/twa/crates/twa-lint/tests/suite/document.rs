use twa_lint::{Definition, RULES};

const DOCUMENT: &str = include_str!("../../../../docs/rules.md");

fn row(Definition { code, reason, message, .. }: Definition) -> String {
    format!("| `{code}` | {reason} | {message} |")
}

#[test]
fn the_document_has_each_rule_in_the_order_of_the_list() {
    let rows: Vec<_> = DOCUMENT.lines().filter(|line| line.starts_with("| `")).collect();
    let rules: Vec<_> = RULES.iter().map(|rule| row(rule.definition())).collect();

    assert_eq!(rows, rules);
}

#[test]
fn the_document_has_a_section_for_each_rule() {
    let sections: Vec<_> = DOCUMENT.lines().filter_map(|line| line.strip_prefix("### ")).collect();
    let codes: Vec<_> = RULES.iter().map(|rule| rule.definition().code).collect();

    assert_eq!(sections, codes);
}
