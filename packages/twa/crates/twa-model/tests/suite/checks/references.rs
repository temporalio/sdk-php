use super::kit::outcome;
use twa_model::verdict::Verdict;

const NO_PHP_ERROR: &str = "StandardNoPhpError";

#[test]
fn an_item_with_a_reference_is_not_known() {
    let body = "$numbers = [1]; foreach ($numbers as &$number) { $number = 0; } unset($number); yield 1; intdiv(1, $numbers[0]);";
    let outcome = outcome("reference-item", body, NO_PHP_ERROR);

    assert_eq!(outcome.verdict, Verdict::Undetermined);
    assert_eq!(outcome.reasons, ["No run of the model breaks the check. The check holds if intdiv at src/Flow.php:41 in run raises no error."]);
}

#[test]
fn a_write_to_a_reference_of_a_static_variable_goes_on() {
    let body = "static $cache = []; $own = &$cache['a']; $own = 1; $own++; yield 1;";
    let outcome = outcome("reference-static", body, "StandardFinishes");

    assert_eq!(outcome.verdict, Verdict::Holds, "{outcome:?}");
}
