use crate::content::{any_text, bool, text};
use twa_ir::value::{Content, Kinds};
use twa_php::language::{Operator, Setting, function};

fn settings(operator: Operator) -> Vec<Setting> {
    Setting::ALL.into_iter().filter(|setting| setting.is_read(&operator.row(), &[Content::any_of(Kinds::FLOAT), text("string"), bool(false)])).collect()
}

fn written(function: &str, name: Option<&str>) -> Vec<Setting> {
    Setting::ALL.into_iter().filter(|setting| setting.is_written(function, name)).collect()
}

#[test]
fn a_float_for_a_declared_type_reads_the_text_of_a_float() {
    assert_eq!(settings(Operator::Typed), [Setting::FloatText]);
    assert_eq!(settings(Operator::Converted), [Setting::FloatText]);
}

#[test]
fn an_operator_of_numbers_reads_no_setting() {
    assert_eq!(settings(Operator::Add), []);
}

#[test]
fn a_function_with_a_local_number_reads_the_locale() {
    let row = function("sprintf").unwrap().row();

    assert!(Setting::Locale.is_read(&row, &[any_text()]));
    assert!(!Setting::Patterns.is_read(&row, &[any_text()]));
}

#[test]
fn a_function_writes_the_setting_that_its_argument_names() {
    assert_eq!(written("ini_set", Some("precision")), [Setting::FloatText]);
    assert_eq!(written("ini_set", Some("serialize_precision")), [Setting::FloatText]);
    assert_eq!(written("ini_set", Some("pcre.jit")), [Setting::Patterns]);
    assert_eq!(written("ini_set", Some("memory_limit")), []);
    assert_eq!(written("ini_restore", None), [Setting::FloatText, Setting::Patterns, Setting::Calendars]);
    assert_eq!(written("setlocale", None), [Setting::Locale]);
}

#[test]
fn a_changed_setting_can_make_a_function_fail() {
    let row = |name: &str| function(name).unwrap().row();

    assert!(Setting::Patterns.can_fail(&row("carbon\\carbon::tomorrow")));
    assert!(!Setting::Patterns.can_fail(&row("preg_match")));
    assert!(Setting::Calendars.can_fail(&row("intlcal_from_date_time")));
    assert!(!Setting::FloatText.can_fail(&row("intlcal_from_date_time")));
}

#[test]
fn a_text_can_become_a_float_in_json() {
    let row = |name: &str| function(name).unwrap().row();

    assert!(Setting::FloatText.is_read(&row("json_encode"), &[any_text()]));
    assert!(!Setting::FloatText.is_read(&row("strlen"), &[any_text()]));
}
