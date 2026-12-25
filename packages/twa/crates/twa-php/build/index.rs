use mago_codex::metadata::constant::ConstantMetadata;
use mago_codex::symbol::SymbolKind;
use mago_database::DatabaseReader;
use mago_php_version::PHPVersion;
use mago_prelude::Prelude;
use mago_span::Span;
use std::collections::BTreeSet;

const ALWAYS_PRESENT: [&str; 9] = ["core", "date", "hash", "json", "pcre", "random", "reflection", "spl", "standard"];
const FIELDS_OF_PHP: [&str; 2] = ["public readonly ", "public string "];
const ACCESSORS_WITHOUT_A_METHOD: [&str; 4] = ["public function __get(", "public function __set(", "public function __isset(", "public function __unset("];
const CASES_OF_PHP: &str = "public static function cases()";
const NUMBERS_OF_THE_BUILD: [&str; 7] =
    ["PHP_DEBUG", "PHP_MAJOR_VERSION", "PHP_MINOR_VERSION", "PHP_RELEASE_VERSION", "PHP_VERSION_ID", "PHP_ZTS", "ZEND_VM_KIND"];
const FLAGS_OF_THE_BUILD: [&str; 1] = ["PHP_CLI_PROCESS_TITLE"];
const STARTED_FIELDS: [(&str, &str); 2] = [("protected $message;", "protected $message = '';"), ("protected $code;", "protected $code = 0;")];
const MODIFIERS: [&str; 6] = ["abstract", "final", "private", "protected", "public", "static"];
const TEXT: &str = "text";
const MIXED: &str = "mixed";
const QUOTES: [char; 2] = ['\'', '"'];
const MARK: &str = "#[Mago\\";

fn is_always_present(prelude: &Prelude, span: &Span) -> bool {
    let file = prelude.database.get_ref(&span.file_id).unwrap();
    let name = String::from_utf8_lossy(&file.name);
    let extension = name.rsplit('/').next().and_then(|name| name.strip_suffix(".php"));

    extension.is_some_and(|extension| ALWAYS_PRESENT.contains(&extension))
}

fn text(prelude: &Prelude, span: &Span) -> String {
    let file = prelude.database.get_ref(&span.file_id).unwrap();
    let text = &file.contents[span.start.offset as usize..span.end.offset as usize];

    String::from_utf8_lossy(text).into_owned()
}

pub fn classes(prelude: &Prelude, are_always_present: bool) -> Vec<String> {
    let classes = prelude.metadata.class_likes.values().filter(|class| class.is_available_in_version(PHPVersion::PHP84));
    let rows = classes.filter(|class| is_always_present(prelude, &class.span) == are_always_present).map(|class| {
        let text = text(prelude, &class.span);
        let name = class.original_name.to_string();
        let head = name.rsplit_once('\\').map(|(namespace, _)| format!("namespace {namespace};\n{}", imports(prelude, &class.span))).unwrap_or_default();
        let has_fields = !matches!(class.kind, SymbolKind::Interface | SymbolKind::Enum);
        let is_field = |line: &&str| FIELDS_OF_PHP.iter().any(|field| line.starts_with(field));
        let is_from_php = |line: &&str| !has_fields && is_field(line) || class.kind == SymbolKind::Enum && line.starts_with(CASES_OF_PHP);
        let is_accessor = |line: &&str| ACCESSORS_WITHOUT_A_METHOD.iter().any(|method| line.starts_with(method));
        let is_kept = |line: &&str| !line.starts_with(MARK) && !is_from_php(line) && !is_accessor(line);
        let mut methods = BTreeSet::new();
        let is_first = |line: &&str| method(line).is_none_or(|name| methods.insert(name));
        let text: String = text.lines().map(str::trim).filter(is_kept).filter(is_first).map(|line| format!("{}\n", started(line))).collect();

        format!("({:?}, {:?}, {:?}),\n", name.to_ascii_lowercase(), format!("php://{name}"), format!("<?php\n{head}{text}"))
    });
    let mut rows: Vec<_> = rows.collect();
    rows.sort();

    rows
}

fn started(line: &str) -> &str {
    STARTED_FIELDS.iter().find(|(field, _)| *field == line).map_or(line, |(_, started)| started)
}

fn method(line: &str) -> Option<String> {
    let (modifiers, rest) = line.split_once("function ")?;
    let is_declared = modifiers.split_whitespace().all(|word| MODIFIERS.contains(&word));

    is_declared.then(|| rest.split('(').next().unwrap_or_default().to_ascii_lowercase())
}

fn imports(prelude: &Prelude, span: &Span) -> String {
    let file = prelude.database.get_ref(&span.file_id).unwrap();
    let text = String::from_utf8_lossy(&file.contents).into_owned();
    let lines: BTreeSet<_> = text.lines().map(str::trim).filter(|line| line.starts_with("use ")).collect();

    lines.into_iter().map(|line| format!("{line}\n")).collect()
}

fn known<'v>(name: &str, value: &'v str) -> &'v str {
    if value.parse::<f64>().is_ok() {
        return value;
    }
    match value {
        _ if NUMBERS_OF_THE_BUILD.contains(&name) => "int",
        "true" | "false" => "bool",
        _ if FLAGS_OF_THE_BUILD.contains(&name) => "bool",
        _ if value.starts_with("(float)") => "float",
        _ if name.starts_with("STD") => "resource",
        _ => TEXT,
    }
}

fn value(prelude: &Prelude, constant: &ConstantMetadata) -> Option<String> {
    let text = text(prelude, &constant.span);

    text.trim_end_matches(';').rsplit_once('=').map(|(_, value)| value.trim().to_owned())
}

pub fn kind(prelude: &Prelude, constant: &ConstantMetadata) -> String {
    let value = value(prelude, constant).unwrap_or_default();
    match known(&constant.name.to_string(), &value) {
        number if number.parse::<i64>().is_ok() => "int".into(),
        number if number.parse::<f64>().is_ok() => "float".into(),
        TEXT if !value.starts_with(QUOTES) && !is_always_present(prelude, &constant.span) => MIXED.into(),
        kind => kind.to_owned(),
    }
}

pub fn constants(prelude: &Prelude) -> Vec<String> {
    let constants = prelude.metadata.constants.values().filter(|constant| is_always_present(prelude, &constant.span));
    let rows = constants.filter_map(|constant| Some(format!("{} {}\n", constant.name, known(&constant.name.to_string(), &value(prelude, constant)?))));
    let mut rows: Vec<_> = rows.collect();
    rows.sort();

    rows
}
