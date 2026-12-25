use crate::content::{any_int, any_text, array_of, call, either, int, null, object, result, text};
use twa_ir::effect::{Read, Throws, Writes};
use twa_ir::value::Content;
use twa_php::language::{self, Class, constant_read, function_class};
use twa_php::versions::Versions;

fn reads(name: &str) -> Vec<Read> {
    call(name, &[]).reads
}

#[test]
fn a_classed_function_with_plain_arguments_changes_nothing() {
    let effect = call("curl_strerror", &[any_int()]);

    assert_eq!(effect.reads, []);
    assert_eq!(effect.writes, Writes::Nothing);
    assert_eq!(effect.throws, Throws::Any);
    assert!(effect.calls);
    assert!(!effect.is_assumed);
}

#[test]
fn a_classed_function_can_change_its_objects() {
    assert_eq!(call("gmp_add", &[object("Order"), int(1)]).writes, Writes::Given);
    assert_eq!(call("gmp_add", &[array_of(object("Order")), int(1)]).writes, Writes::Given);
}

#[test]
fn a_classed_function_gives_a_value_of_its_type() {
    assert_eq!(result(&call("curl_strerror", &[int(1)])), either([null(), any_text()]));
}

#[test]
fn an_abstract_method_has_no_known_effect() {
    assert_eq!(function_class("iterator::current"), Some(Class::NotKnown("the class of the object decides")));
    assert!(call("Iterator::current", &[object("Iterator")]).is_assumed);
}

#[test]
fn each_extension_has_its_effects() {
    assert_eq!(reads("curl_exec"), [Read::Input]);
    assert_eq!(reads("mysqli_query"), [Read::Input]);
    assert_eq!(reads("Redis::get"), [Read::Input]);
    assert_eq!(reads("socket_read"), [Read::Input]);
    assert_eq!(reads("PDOStatement::fetch"), [Read::Input]);
    assert_eq!(reads("fwrite"), [Read::Output]);
    assert_eq!(reads("header"), [Read::Output]);
    assert_eq!(reads("pcntl_fork"), [Read::Output]);
    assert_eq!(reads("posix_getpid"), [Read::Environment]);
    assert_eq!(reads("memory_get_usage"), [Read::Environment]);
    assert_eq!(reads("spl_object_id"), [Read::Environment]);
    assert_eq!(reads("gc_collect_cycles"), [Read::SharedState]);
    assert_eq!(reads("time_sleep_until"), [Read::Pause]);
    assert_eq!(reads("gettimeofday"), [Read::Clock]);
    assert_eq!(reads("sodium_crypto_secretbox_keygen"), [Read::Random]);
    assert_eq!(reads("sodium_crypto_secretbox"), []);
    assert_eq!(reads("openssl_random_pseudo_bytes"), [Read::Random]);
    assert_eq!(reads("openssl_digest"), []);
    assert_eq!(reads("imagecreatefrompng"), [Read::Input]);
    assert_eq!(reads("imagesx"), []);
    assert_eq!(reads("bcadd"), [Read::Setting]);
    assert_eq!(reads("gmp_random_bits"), [Read::Random]);
    assert_eq!(reads("gmp_add"), []);
    assert_eq!(reads("session_start"), [Read::SharedState]);
}

#[test]
fn data_of_the_process_is_shared() {
    assert_eq!(reads("apcu_inc"), [Read::SharedState]);
    assert_eq!(reads("apcu_fetch"), [Read::SharedState]);
    assert_eq!(reads("apcu_enabled"), [Read::Environment]);
}

#[test]
fn the_garbage_collector_decides_the_size_of_a_weak_map() {
    let map = [object("WeakMap")];

    assert_eq!(call("WeakMap::count", &map).reads, [Read::Environment]);
    for name in ["iterator_count", "iterator_to_array", "iterator_apply"] {
        assert_eq!(call(name, &map).reads, [Read::Environment], "{name}");
    }
    assert_eq!(call("WeakMap::getIterator", &map).reads, [Read::Environment]);
    assert_eq!(call("count", &map).reads, [Read::Environment]);
    assert_eq!(call("count", &[Content::any()]).reads, []);
    assert_eq!(call("WeakMap::offsetGet", &[object("WeakMap"), object("Order")]).reads, []);
    assert_eq!(call("WeakReference::get", &[object("WeakReference")]).reads, [Read::Environment]);
}

#[test]
fn an_engine_without_a_seed_reads_random() {
    for class in ["Random\\Engine\\Mt19937", "Random\\Engine\\PcgOneseq128XslRr64", "Random\\Engine\\Xoshiro256StarStar"] {
        let made = |operands: &[Content]| call(&format!("{class}::__construct"), &[&[object(class)], operands].concat());

        assert_eq!(made(&[]).reads, [Read::Random]);
        assert_eq!(made(&[null()]).reads, [Read::Random]);
        assert_eq!(made(&[null()]).can_read, []);
        assert_eq!(made(&[int(5)]).reads, []);
        assert_eq!(made(&[Content::any()]).can_read, [Read::Random]);
    }
}

#[test]
fn a_secure_engine_gives_random_numbers() {
    let made = |engine| call("Random\\Randomizer::__construct", &[object("Random\\Randomizer"), engine]).reads;

    assert_eq!(made(object("Random\\Engine\\Secure")), [Read::Random]);
    assert_eq!(made(object("Random\\Engine\\Mt19937")), []);
}

#[test]
fn an_order_by_the_locale_reads_the_environment() {
    for name in ["sort", "rsort", "asort", "arsort", "ksort", "krsort", "array_unique", "array_multisort"] {
        let sorted = |flag| call(name, &[array_of(any_text()), flag]).reads;

        assert_eq!(sorted(int(5)), [Read::Environment, Read::Setting], "{name}");
        assert_eq!(sorted(int(6)), [], "{name}");
        assert_eq!(sorted(int(0)), [], "{name}");
        assert_eq!(sorted(any_int()), [Read::Setting], "{name}");
    }
}

#[test]
fn an_order_in_an_object_by_the_locale_reads_the_environment() {
    for name in ["ArrayObject::asort", "ArrayObject::ksort", "ArrayIterator::asort", "ArrayIterator::ksort"] {
        let sorted = |flag| call(name, &[object("ArrayObject"), int(flag)]).reads;

        assert_eq!(sorted(5), [Read::Environment, Read::Setting], "{name}");
        assert_eq!(sorted(0), [], "{name}");
    }
}

#[test]
fn a_function_that_knows_letters_by_the_locale_reads_a_setting() {
    for name in ["ctype_alpha", "basename", "pathinfo", "str_getcsv", "escapeshellarg"] {
        assert_eq!(call(name, &[any_text()]).reads, [Read::Setting], "{name}");
    }
}

#[test]
fn a_question_for_the_locale_changes_nothing() {
    assert_eq!(call("setlocale", &[int(6), int(0)]).reads, [Read::Environment]);
    assert_eq!(call("setlocale", &[int(6), text("0")]).reads, [Read::Environment]);
    assert_eq!(call("setlocale", &[int(6), text("de_DE")]).reads, [Read::SharedState, Read::Environment]);
    assert_eq!(call("setlocale", &[int(6), text("de_DE")]).can_read, []);
}

#[test]
fn a_formatter_without_a_locale_takes_the_one_of_the_process() {
    for class in ["Collator", "NumberFormatter"] {
        let made = |locale| call(&format!("{class}::__construct"), &[object(class), locale, int(1)]).reads;

        assert_eq!(made(null()), [Read::Setting, Read::Environment]);
        assert_eq!(made(text("")), [Read::Setting, Read::Environment]);
        assert_eq!(made(text("de")), []);
        assert_eq!(made(any_text()), [Read::Setting]);
    }
}

#[test]
fn a_date_format_reads_the_zone_only_for_a_field_that_needs_it() {
    let formatted = |format| call("date", &[text(format), any_int()]).reads;

    assert_eq!(formatted("G"), [Read::TimeZone]);
    assert_eq!(formatted("s"), []);
    assert_eq!(formatted("U"), []);
    assert_eq!(formatted("\\G s"), []);
    assert_eq!(call("date", &[any_text(), any_int()]).reads, [Read::TimeZone]);
    assert_eq!(call("gmdate", &[text("G"), any_int()]).reads, []);
}

#[test]
fn a_stream_in_memory_is_no_input() {
    assert_eq!(call("fopen", &[text("php://memory"), text("r+")]).reads, []);
    assert_eq!(call("fopen", &[text("php://temp/maxmemory:1024"), text("r+")]).reads, []);
    assert_eq!(call("fopen", &[text("php://input"), text("r")]).reads, [Read::Input]);
    assert_eq!(call("fopen", &[any_text(), text("r")]).reads, [Read::Input]);
    assert_eq!(call("fopen", &[any_text(), text("r")]).can_read, []);
}

#[test]
fn a_parser_of_a_text_reads_a_file_only_with_a_flag() {
    let document = object("DOMDocument");

    assert_eq!(call("DOMDocument::loadXML", &[document.clone(), any_text()]).reads, []);
    assert_eq!(call("DOMDocument::loadXML", &[document.clone(), any_text(), int(2)]).reads, [Read::Input]);
    assert_eq!(call("DOMDocument::load", &[document, any_text()]).reads, [Read::Input]);
}

#[test]
fn a_default_of_the_process_is_a_setting_and_a_change_is_shared() {
    assert_eq!(call("mb_internal_encoding", &[]).reads, [Read::Setting]);
    assert_eq!(call("mb_internal_encoding", &[text("UTF-8")]).reads, [Read::SharedState]);
    assert_eq!(call("mb_internal_encoding", &[null()]).reads, [Read::Setting]);
    assert_eq!(call("bcscale", &[]).reads, [Read::Setting]);
    assert_eq!(call("bcscale", &[int(2)]).reads, [Read::SharedState]);
}

#[test]
fn a_constant_of_the_machine_is_not_a_constant_of_the_language() {
    for name in ["PHP_VERSION", "PHP_VERSION_ID", "PHP_OS", "PHP_OS_FAMILY", "PHP_INT_SIZE", "DIRECTORY_SEPARATOR", "PHP_EOL", "SODIUM_LIBRARY_VERSION"] {
        assert_eq!(constant_read(name), Some(Read::Environment), "{name}");
    }
    for name in ["E_NOTICE", "SORT_ASC", "M_PI", "JSON_THROW_ON_ERROR", "CURLOPT_URL"] {
        assert_eq!(constant_read(name), None, "{name}");
    }
}

#[test]
fn a_constant_with_a_number_of_the_system_is_a_setting() {
    for name in ["SIGTERM", "LC_ALL", "AF_INET", "E_ALL", "T_STRING", "PHP_INT_MAX", "UV::AF_INET"] {
        assert_eq!(constant_read(name), Some(Read::Setting), "{name}");
    }
}

#[test]
fn an_order_in_a_list_that_the_function_writes_reads_the_environment() {
    let (_, row) = language::function("sort").unwrap().written().remove(0);
    let written = |flag| language::effect(&row, &[array_of(any_text()), int(flag)], Versions::ALL).reads;

    assert_eq!(written(5), [Read::Environment, Read::Setting]);
    assert_eq!(written(0), []);
}
