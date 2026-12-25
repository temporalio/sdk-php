use crate::content::{any_int, any_text, call, either, int, object, text};
use twa_ir::effect::{Outcome, Read, Throws};
use twa_ir::value::Content;

#[test]
fn a_date_without_a_time_reads_the_clock() {
    assert_eq!(call("date", &[text("Y")]).reads, [Read::Clock, Read::TimeZone]);
    assert_eq!(call("date", &[text("Y"), any_int()]).reads, [Read::TimeZone]);
    assert_eq!(call("gmdate", &[text("Y"), int(5)]).reads, []);
}

#[test]
fn a_random_number_reads_random() {
    assert_eq!(call("random_int", &[int(1), int(6)]).reads, [Read::Random]);
}

#[test]
fn a_file_function_without_a_row_reads_input() {
    assert_eq!(call("fopen", &[text("a"), text("r")]).reads, [Read::Input]);
    assert_eq!(call("file_get_contents", &[text("a")]).reads, [Read::Input]);
    assert_eq!(call("file_put_contents", &[text("a"), text("b")]).reads, [Read::Output]);
}

#[test]
fn an_export_that_is_not_returned_gives_output() {
    assert_eq!(call("var_export", &[int(1)]).reads, [Read::Output]);
    assert_eq!(call("var_export", &[int(1), crate::content::bool(true)]).reads, []);
}

#[test]
fn a_random_number_between_limits_in_order_has_no_wrong_limit() {
    let throws = |first, last| call("random_int", &[int(first), int(last)]).throws;

    assert_eq!(throws(1, 6), Throws::Classes(vec!["Random\\RandomException".into()]));
    assert_eq!(throws(6, 1), Throws::Classes(vec!["Random\\RandomException".into(), "ValueError".into()]));
}

#[test]
fn a_new_connection_reads_input() {
    assert_eq!(call("PDO::__construct", &[object("PDO"), text("sqlite:a")]).reads, [Read::Input]);
}

#[test]
fn a_generator_with_a_seed_reads_no_random() {
    assert_eq!(call("Random\\Randomizer::__construct", &[object("Random\\Randomizer")]).reads, [Read::Random]);
    assert_eq!(call("Random\\Randomizer::__construct", &[object("Random\\Randomizer"), object("Random\\Engine\\Mt19937")]).reads, []);
}

#[test]
fn a_key_from_a_seed_reads_no_random() {
    assert_eq!(call("sodium_crypto_sign_keypair", &[]).reads, [Read::Random]);
    assert_eq!(call("sodium_crypto_sign_seed_keypair", &[text("a")]).reads, []);
}

#[test]
fn a_sleep_reads_a_pause() {
    assert_eq!(call("sleep", &[int(1)]).reads, [Read::Pause]);
}

#[test]
fn a_known_relative_text_certainly_reads_the_clock() {
    let can_read = |operands: &[_]| call("DateTime::__construct", &[&[object("DateTime")], operands].concat()).can_read;

    assert_eq!(can_read(&[]), []);
    assert_eq!(can_read(&[crate::content::null()]), []);
    assert_eq!(can_read(&[text("now")]), []);
    assert_eq!(can_read(&[text("+1 day")]), []);
}

#[test]
fn an_unknown_text_can_read_the_clock() {
    let effect = |time| call("DateTime::__construct", &[object("DateTime"), time]);

    assert_eq!(effect(any_text()).reads, [Read::Clock, Read::TimeZone]);
    assert_eq!(effect(any_text()).can_read, [Read::Clock, Read::TimeZone]);
    assert_eq!(effect(either([text("now"), text("2024-01-01")])).can_read, [Read::Clock]);
    assert_eq!(call("Carbon\\CarbonImmutable::parse", &[any_text()]).can_read, [Read::Clock, Read::TimeZone]);
}

#[test]
fn a_distance_from_a_moment_reads_no_zone() {
    let reads = |time| call("strtotime", &[text(time), int(5)]).reads;

    assert_eq!(reads("+30 minutes"), []);
    assert_eq!(reads("2024-01-01 12:30"), [Read::TimeZone]);
    assert_eq!(reads("2024-01-01 12:30 UTC"), []);
}

#[test]
fn a_part_of_a_date_that_is_the_same_in_each_zone_reads_no_zone() {
    let reads = |format| call("date", &[text(format), int(5)]).reads;

    assert_eq!(reads("s"), []);
    assert_eq!(reads("U"), []);
    assert_eq!(reads("H"), [Read::TimeZone]);
}

#[test]
fn a_text_function_without_an_encoding_can_read_a_setting() {
    assert_eq!(call("mb_strlen", &[text("a")]).can_read, [Read::Setting]);
    assert_eq!(call("mb_strlen", &[text("a"), text("UTF-8")]).reads, []);
}

#[test]
fn a_text_that_starts_with_a_moment_reads_no_clock() {
    let date = object("DateTimeImmutable");
    let reads = |text: Content| call("DateTimeImmutable::__construct", &[date.clone(), text]).reads;

    assert_eq!(reads(Content::text_after(&text("@"))), []);
    assert_eq!(reads(text("@-5")), []);
    assert_eq!(reads(either([Content::text_after(&text("@")), text("@5")])), []);
    assert_eq!(reads(Content::text_after(&text("+"))), [Read::Clock, Read::TimeZone]);
    assert_eq!(reads(either([Content::text_after(&text("@")), any_int()])), [Read::Clock, Read::TimeZone]);
}

#[test]
fn a_path_that_starts_with_temporary_memory_reads_no_input() {
    assert_eq!(call("fopen", &[Content::text_after(&text("php://temp/maxmemory:")), text("r")]).reads, []);
    assert_eq!(call("fopen", &[Content::text_after(&text("php://")), text("r")]).reads, [Read::Input]);
}

#[test]
fn a_formatted_text_starts_with_the_text_before_the_first_value() {
    let result = |format: Content| call("sprintf", &[format, any_int()]).result;

    assert_eq!(result(text("@%d")), Outcome::Value(Content::text_after(&text("@"))));
    assert_eq!(result(any_text()), Outcome::Value(any_text()));
}
