use super::body::{Call, Found};
use super::file::{Scan, text};
use super::rule::Rule;
use mago_syntax::cst;

pub(super) const SHARED_STATE: &str = "shared state";

pub(super) const RULE: Rule = Rule {
    reason: SHARED_STATE,
    functions: &[
        "gc_collect_cycles",
        "gc_enable",
        "gc_disable",
        "gc_mem_caches",
        "ini_set",
        "ini_alter",
        "ini_restore",
        "date_default_timezone_set",
        "setlocale",
        "locale_set_default",
        "set_include_path",
        "restore_include_path",
        "set_time_limit",
        "error_reporting",
        "set_error_handler",
        "restore_error_handler",
        "set_exception_handler",
        "restore_exception_handler",
        "register_shutdown_function",
        "register_tick_function",
        "unregister_tick_function",
        "dl",
        "chdir",
        "chroot",
        "umask",
    ],
    variables: &["$GLOBALS"],
    ..Rule::NONE
};

pub(super) fn written_parameter(function: &str) -> Option<&'static [u8]> {
    let parameter: &[u8] = match function {
        "array_push"
        | "array_pop"
        | "array_shift"
        | "array_unshift"
        | "array_splice"
        | "array_multisort"
        | "array_walk"
        | "array_walk_recursive"
        | "shuffle"
        | "sort"
        | "rsort"
        | "asort"
        | "arsort"
        | "ksort"
        | "krsort"
        | "usort"
        | "uasort"
        | "uksort"
        | "natsort"
        | "natcasesort"
        | "reset"
        | "end"
        | "next"
        | "prev" => b"array",
        "settype" => b"var",
        "headers_sent" => b"filename",
        "stream_select" | "socket_select" | "mysqli_poll" => b"read",
        "pcntl_wait" => b"status",
        "sodium_memzero" | "sodium_increment" => b"string",
        "sodium_add" => b"string1",
        "sodium_crypto_generichash_update"
        | "sodium_crypto_generichash_final"
        | "sodium_crypto_secretstream_xchacha20poly1305_push"
        | "sodium_crypto_secretstream_xchacha20poly1305_pull"
        | "sodium_crypto_secretstream_xchacha20poly1305_rekey" => b"state",
        _ => return None,
    };

    Some(parameter)
}

impl<'a> Scan<'a> {
    pub(super) fn write(&self, target: &cst::Expression, found: &mut Found) {
        match target {
            cst::Expression::Variable(cst::Variable::Direct(var)) => {
                if let Some(property) = found.references.get(&text(var.name)) {
                    self.hit(var, property.clone(), SHARED_STATE, found);
                }
            }
            cst::Expression::Access(cst::Access::Property(_)) => found.calls.push(Call::Effect),
            cst::Expression::Access(cst::Access::StaticProperty(access)) => self.hit(access, self.source(access), SHARED_STATE, found),
            cst::Expression::ArrayAccess(access) => self.write(access.array, found),
            cst::Expression::ArrayAppend(append) => self.write(append.array, found),
            cst::Expression::Array(array) => self.write_elements(&array.elements, found),
            cst::Expression::List(list) => self.write_elements(&list.elements, found),
            _ => {}
        }
    }

    pub(super) fn write_elements(&self, elements: &cst::TokenSeparatedSequence<cst::ArrayElement>, found: &mut Found) {
        for element in elements.iter() {
            match element {
                cst::ArrayElement::KeyValue(item) => self.write(item.value, found),
                cst::ArrayElement::Value(item) => self.write(item.value, found),
                _ => {}
            }
        }
    }
}
