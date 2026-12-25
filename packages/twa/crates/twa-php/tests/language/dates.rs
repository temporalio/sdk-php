use crate::content::{any_text, call, object, result, text};
use twa_ir::effect::{Read, Throws};
use twa_ir::value::{Content, Kinds};
use twa_php::language;

#[test]
fn a_fixed_date_reads_no_clock() {
    let zone = object("DateTimeZone");
    let date = object("DateTimeImmutable");

    assert_eq!(call("DateTimeImmutable::__construct", &[date.clone(), text("2020-01-02"), zone.clone()]).reads, []);
    assert_eq!(call("DateTimeImmutable::__construct", &[date.clone(), text("+1 day"), zone]).reads, [Read::Clock]);
    assert_eq!(call("DateTimeImmutable::__construct", &[date]).reads, [Read::Clock, Read::TimeZone]);
}

#[test]
fn a_known_date_raises_nothing() {
    let date = object("DateTimeImmutable");

    assert_eq!(call("DateTimeImmutable::__construct", &[date.clone(), text("now")]).throws, Throws::Nothing);
    assert_eq!(call("DateTimeImmutable::__construct", &[date, any_text()]).throws, Throws::Classes(vec!["Exception".into()]));
}

#[test]
fn a_method_on_null_raises() {
    assert_eq!(call("DateTimeImmutable::getTimestamp", &[crate::content::null()]).throws, Throws::Classes(vec!["Error".into()]));
}

#[test]
fn a_changed_date_is_the_same_object() {
    let date = object("DateTime");

    assert_eq!(result(&call("DateTime::setTimestamp", &[date.clone(), crate::content::int(1)])), date);
}

#[test]
fn a_message_of_an_exception_is_a_text() {
    let effect = call("InvalidArgumentException::getMessage", &[object("InvalidArgumentException")]);

    assert_eq!(language::method("InvalidArgumentException", "getMessage").unwrap().name(), "exception::getmessage");
    assert_eq!(result(&effect), Content::any_of(Kinds::TEXT));
    assert_eq!(effect.throws, Throws::Nothing);
}

#[test]
fn a_format_with_a_whole_date_and_an_hour_reads_no_clock() {
    let zone = object("DateTimeZone");
    let reads = |format: &str| call("DateTimeImmutable::createFromFormat", &[text(format), any_text(), zone.clone()]).reads;

    assert_eq!(reads("Y-m-d H"), []);
    assert_eq!(reads("Y-m-d"), [Read::Clock]);
    assert_eq!(reads("Y-m \\d H"), [Read::Clock]);
    assert_eq!(reads("!d"), []);
}
