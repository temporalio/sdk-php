use crate::content::{any_int, any_text, call, int, object, result, text};
use twa_ir::effect::{Read, Throws};
use twa_ir::value::Content;
use twa_php::language;

#[test]
fn an_interval_of_seconds_is_pure() {
    let effect = call("Carbon\\CarbonInterval::seconds", &[any_int()]);

    assert!(effect.is_pure());
    assert_eq!(effect.throws, Throws::Nothing);
    assert_eq!(result(&effect), Content::instance("Carbon\\CarbonInterval".into()));
}

#[test]
fn the_date_of_now_reads_the_clock() {
    assert_eq!(call("Carbon\\Traits\\Creator::now", &[text("UTC")]).reads, [Read::Clock]);
    assert_eq!(call("Carbon\\CarbonImmutable::now", &[]).reads, [Read::Clock, Read::TimeZone]);
}

#[test]
fn a_configuration_reads_the_environment() {
    let effect = call("config", &[text("app.name")]);

    assert_eq!(effect.reads, [Read::Environment]);
    assert_eq!(effect.throws, Throws::Nothing);
}

#[test]
fn a_logger_gives_output() {
    let effect = call("Psr\\Log\\LoggerInterface::info", &[object("Psr\\Log\\LoggerInterface"), any_text()]);

    assert_eq!(effect.reads, [Read::Output]);
    assert_eq!(effect.throws, Throws::Nothing);
}

#[test]
fn a_new_identifier_reads_random() {
    assert_eq!(call("Ramsey\\Uuid\\Uuid::uuid4", &[]).reads, [Read::Random]);
    assert_eq!(call("Symfony\\Component\\Uid\\Uuid::v7", &[]).reads, [Read::Clock, Read::Random]);
}

#[test]
fn a_method_that_a_library_changes_has_no_row() {
    assert!(language::method("Carbon\\CarbonImmutable", "setISODate").is_none());
}

#[test]
fn a_moved_date_raises_nothing_for_a_number() {
    let date = object("Carbon\\CarbonImmutable");

    assert_eq!(call("Carbon\\CarbonImmutable::addMinutes", &[date, int(5)]).throws, Throws::Nothing);
}
