use crate::library::Shelf;
use crate::phpt::Test;
use mago_allocator::LocalArena;
use mago_database::file::File;
use mago_names::ResolvedNames;
use mago_names::resolver::NameResolver;
use mago_syntax::cst::{Expression, Node};
use mago_syntax::parser::parse_file;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

const NAMES: &str = include_str!("names.txt");
const LANGUAGE: &str = "Core";
const FUNCTIONS: &str = "
    var_dump var_export print_r printf sprintf vprintf vsprintf
    is_null is_bool is_int is_integer is_long is_float is_double is_string is_array is_object is_scalar is_iterable is_callable is_countable is_numeric
    boolval intval floatval doubleval strval settype gettype get_debug_type
    count sizeof chr ord constant call_user_func call_user_func_array spl_autoload_register spl_object_id iterator_to_array
    in_array array_slice array_key_exists key_exists array_keys array_values array_merge array_push array_pop array_shift array_unshift
    array_map array_filter array_key_first array_key_last range current key next reset end
    implode join explode str_repeat substr strtoupper strtolower ucfirst trim str_replace
    max min abs intdiv";
const PROCESS_FUNCTIONS: &str = "
    zend_version get_included_files get_required_files get_declared_classes get_declared_traits get_declared_interfaces
    get_defined_functions get_defined_constants get_resources get_resource_type get_resource_id get_loaded_extensions
    extension_loaded get_extension_funcs gc_status gc_mem_caches";
const CLASSES: &str = "
    badfunctioncallexception badmethodcallexception domainexception invalidargumentexception lengthexception logicexception
    outofboundsexception outofrangeexception overflowexception rangeexception runtimeexception underflowexception unexpectedvalueexception";
const SAME_INI: [(&str, &[&str]); 14] = [
    ("zend.enable_gc", &["1"]),
    ("zend.assertions", &["1"]),
    ("assert.exception", &["1"]),
    ("precision", &["14"]),
    ("serialize_precision", &["-1"]),
    ("error_reporting", &["E_ALL", "-1", "32767"]),
    ("memory_limit", &["128M", "2G", "-1"]),
    ("short_open_tag", &["1", "on", "0", "off"]),
    ("display_errors", &["1"]),
    ("log_errors", &["0"]),
    ("html_errors", &["0"]),
    ("report_memleaks", &["1"]),
    ("error_log", &[""]),
    ("variables_order", &["EGPCS", "egpcs"]),
];
const SKIPS: [&str; 12] = [
    "function_exists",
    "class_exists",
    "extension_loaded",
    "ini_get",
    "setlocale",
    "PHP_DEBUG",
    "PHP_ZTS",
    "PHP_OS",
    "defined(",
    "PHP_INT_SIZE != 4",
    "PHP_INT_MAX !== 2147483647",
    "(1 << 31) > 0",
];

static BUILT_IN: LazyLock<HashMap<(&str, &str), &str>> = LazyLock::new(|| {
    let lines = NAMES.lines().map(|line| line.split_whitespace().collect::<Vec<_>>());

    lines.map(|words| ((words[0], words[2]), words[1])).collect()
});

pub fn refusal(test: &Test) -> Option<String> {
    ini(&test.ini).or_else(|| short_tag(&test.ini, &test.code)).or_else(|| skip(&test.skip)).or_else(|| code(&test.code))
}

fn ini(text: &str) -> Option<String> {
    let mut settings = text.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with(';'));
    let is_same = |line: &str| {
        let (name, value) = line.split_once('=').unwrap_or((line, ""));
        let (name, value) = (name.trim(), value.trim().trim_matches('"'));

        name.starts_with("opcache.") || SAME_INI.iter().any(|(known, values)| *known == name && values.contains(&value))
    };

    settings.find(|line| !is_same(line)).map(|line| format!("INI {}", line.split('=').next().unwrap_or_default().trim()))
}

fn short_tag(ini: &str, code: &[u8]) -> Option<String> {
    let is_off = |line: &str| line.split_once('=').is_some_and(|(name, value)| name.trim() == "short_open_tag" && ["0", "off"].contains(&value.trim()));
    let code = String::from_utf8_lossy(code);
    let is_short = |tag: &str| !tag.starts_with('=') && !tag.get(..3).is_some_and(|name| name.eq_ignore_ascii_case("php"));

    (ini.lines().any(is_off) && code.split("<?").skip(1).any(is_short)).then(|| "INI short_open_tag".into())
}

fn skip(text: &str) -> Option<String> {
    let word = SKIPS.iter().find(|word| text.contains(**word)).map(|word| format!("SKIPIF {word}"));

    word.or_else(|| {
        let report = interpreter::run(text.trim().as_bytes(), "/skip.php", &Shelf::new());
        let is_skipped = report.unknown.is_none() && report.printed.trim_ascii_start().starts_with(b"skip");

        is_skipped.then(|| "SKIPIF the interpreter prints skip".into())
    })
}

fn code(source: &[u8]) -> Option<String> {
    let arena = LocalArena::new();
    let file = File::ephemeral(b"test.php".to_vec().into(), source.to_vec().into());
    let program = parse_file(&arena, &file);
    if program.has_errors() {
        return Some("Mago gives a syntax error".into());
    }
    let names = NameResolver::new(&arena).resolve(program);
    let mut reader = Reader { names: &names, own: HashSet::new(), functions: vec![], classes: vec![], construct: None };
    reader.read(Node::Program(program));

    reader.refusal()
}

struct Reader<'names, 'arena> {
    names: &'names ResolvedNames<'arena>,
    own: HashSet<(&'static str, String)>,
    functions: Vec<String>,
    classes: Vec<String>,
    construct: Option<&'static str>,
}

impl Reader<'_, '_> {
    fn read(&mut self, node: Node) {
        match node {
            Node::Function(function) => self.declare("function", function.name.value),
            Node::Class(class) => self.declare("class", class.name.value),
            Node::Interface(interface) => self.declare("class", interface.name.value),
            Node::Trait(definition) => self.declare("class", definition.name.value),
            Node::Enum(definition) => self.declare("class", definition.name.value),
            Node::IncludeConstruct(_) | Node::IncludeOnceConstruct(_) | Node::RequireConstruct(_) | Node::RequireOnceConstruct(_) => {
                self.construct = Some("include or require");
            }
            Node::ShellExecuteString(_) => self.construct = Some("shell command"),
            Node::FunctionCall(call) => {
                self.call(call.function);
                return self.read(Node::ArgumentList(&call.argument_list));
            }
            Node::FunctionPartialApplication(call) => return self.call(call.function),
            Node::LocalIdentifier(name) => self.class(name.value, self.names.resolve(name)),
            Node::QualifiedIdentifier(name) => self.class(name.value, self.names.resolve(name)),
            Node::FullyQualifiedIdentifier(name) => self.class(name.value, self.names.resolve(name)),
            _ => {}
        }
        node.visit_children(|child| self.read(child));
    }

    fn declare(&mut self, kind: &'static str, name: &[u8]) {
        self.own.insert((kind, last_part(name)));
    }

    fn class(&mut self, name: &[u8], resolved: Option<&[u8]>) {
        self.classes.push(lower(resolved.unwrap_or(name)));
    }

    fn call(&mut self, callee: &Expression) {
        let Expression::Identifier(name) = callee else { return self.read(Node::Expression(callee)) };
        match name.is_local() {
            true => self.functions.push(last_part(self.names.resolve(name).unwrap_or(name.value()))),
            false => self.functions.push(lower(name.value())),
        }
    }

    fn refusal(&self) -> Option<String> {
        if let Some(construct) = self.construct {
            return Some(construct.into());
        }
        let extension = |kind: &'static str, name: &String| match self.own.contains(&(kind, name.clone())) {
            true => None,
            false => BUILT_IN.get(&(kind, name.as_str())).copied(),
        };
        let is_listed = |list: &str, name: &String| list.split_whitespace().any(|known| known == name);
        let is_known = |name: &String| match extension("function", name) {
            None => true,
            Some(LANGUAGE) => !is_listed(PROCESS_FUNCTIONS, name),
            Some(_) => is_listed(FUNCTIONS, name),
        };
        if let Some(name) = self.functions.iter().find(|name| !is_known(name)) {
            return Some(format!("function {name}"));
        }
        let is_language = |name: &String| extension("class", name).is_none_or(|extension| extension == LANGUAGE) || is_listed(CLASSES, name);

        self.classes.iter().find(|name| !is_language(name)).map(|name| format!("class {name}"))
    }
}

fn lower(name: &[u8]) -> String {
    String::from_utf8_lossy(name).trim_start_matches('\\').to_lowercase()
}

fn last_part(name: &[u8]) -> String {
    lower(name).rsplit('\\').next().unwrap_or_default().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reason(source: &str) -> Option<String> {
        code(format!("<?php {source}").as_bytes())
    }

    #[test]
    fn language_with_output_functions_is_in() {
        assert_eq!(reason("function f($x) { yield $x; } foreach (f(1) as $y) { var_dump($y, strlen('a')); }"), None);
    }

    #[test]
    fn library_function_is_out() {
        assert_eq!(reason("echo 1; f(preg_match('/a/', 'a')); function f() {}"), Some("function preg_match".into()));
    }

    #[test]
    fn library_function_in_a_namespace_is_out() {
        assert_eq!(reason("namespace A; fopen('a', 'r');"), Some("function fopen".into()));
    }

    #[test]
    fn function_of_the_file_with_the_name_of_a_library_function_is_in() {
        assert_eq!(reason("namespace A; function fopen() {} fopen();"), None);
    }

    #[test]
    fn function_that_php_does_not_have_is_in() {
        assert_eq!(reason("absent();"), None);
    }

    #[test]
    fn first_class_callable_of_a_library_function_is_out() {
        assert_eq!(reason("$f = fopen(...);"), Some("function fopen".into()));
    }

    #[test]
    fn class_of_an_extension_is_out() {
        assert_eq!(reason("class A extends ArrayObject {}"), Some("class arrayobject".into()));
    }

    #[test]
    fn class_of_the_language_is_in() {
        assert_eq!(reason("try { throw new RuntimeException; } catch (Error $e) {} $x = Closure::fromCallable('f');"), None);
    }

    #[test]
    fn include_is_out() {
        assert_eq!(reason("include 'a.inc';"), Some("include or require".into()));
    }

    #[test]
    fn syntax_error_is_out() {
        assert_eq!(reason("$x = ;"), Some("Mago gives a syntax error".into()));
    }

    #[test]
    fn setting_with_the_value_of_run_tests_is_in() {
        assert_eq!(ini("zend.assertions = 1\n; text\nopcache.jit=disable\n"), None);
    }

    #[test]
    fn setting_with_an_other_value_is_out() {
        assert_eq!(ini("precision=14\nmemory_limit=2M\n"), Some("INI memory_limit".into()));
    }

    #[test]
    fn condition_that_needs_an_extension_is_out() {
        assert_eq!(skip("<?php if (!extension_loaded('dl_test')) die('skip');"), Some("SKIPIF extension_loaded".into()));
    }

    #[test]
    fn condition_for_64_bits_is_in() {
        assert_eq!(skip("<?php if (PHP_INT_SIZE != 8) die(\"skip this test is for 64bit platform only\"); ?>"), None);
    }
    #[test]
    fn condition_for_32_bits_is_out() {
        let text = "<?php if (PHP_INT_SIZE !== 4)\n    die(\"skip this test is for 32-bit platforms only\"); ?>\n";

        assert_eq!(skip(text), Some("SKIPIF the interpreter prints skip".into()));
    }

    #[test]
    fn short_tag_without_the_setting_is_out() {
        assert_eq!(short_tag("short_open_tag=off", b"<?\necho 1;"), Some("INI short_open_tag".into()));
    }

    #[test]
    fn short_tag_with_the_setting_is_in() {
        assert_eq!(short_tag("short_open_tag=on", b"<?\necho 1;"), None);
    }

    #[test]
    fn full_tags_do_not_need_the_setting() {
        assert_eq!(short_tag("short_open_tag=0", b"<?php $u = 1; ?><?= $u ?>"), None);
    }
}
