use crate::ast::{At, Expr, Node, Operator};
use crate::error::{Error, Result, caught};
use crate::lost::{lost_messages, message_methods};
use crate::project::{Project, ProjectIndex, extends_itself, is_built_in_function};
use crate::sdk::accept_sdk;
use crate::stale::stale_locks;
use mago_allocator::LocalArena;
use mago_database::file::File;
use mago_names::ResolvedNames;
use mago_names::resolver::NameResolver;
use mago_span::HasSpan;
use mago_syntax::cst;
use mago_syntax::parser::parse_file;
use mago_syntax::walker::{self, Walker};
use serde::Serialize;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

mod process_end;
mod unbound_handler;

const WORKFLOW: &str = "Temporal\\Workflow";
const WORKFLOW_METHOD: &str = "Temporal\\Workflow\\WorkflowMethod";
const HANDLERS: [&str; 5] = [
    WORKFLOW_METHOD,
    "Temporal\\Workflow\\SignalMethod",
    "Temporal\\Workflow\\UpdateMethod",
    "Temporal\\Workflow\\UpdateValidatorMethod",
    "Temporal\\Workflow\\QueryMethod",
];
const CONSTRUCTOR: &str = "__construct";

const REPLAY: &str = "Replay can change the workflow result or its actions.";
const WALL_CLOCK: &str = "wall clock";
const RANDOM: &str = "random value";
const SLEEP: &str = "blocking sleep";
const INPUT_OUTPUT: &str = "input or output";
const NETWORK: &str = "network";
const PROCESS: &str = "process";
const ENVIRONMENT: &str = "environment";
const OUTPUT: &str = "output";
const SHARED_STATE: &str = "shared state";
const IDENTITY: &str = "object identity";
const DROPPED: &str = "dropped promise";
const PROMISES: [&str; 5] = ["await", "awaitwithtimeout", "timer", "executeactivity", "executechildworkflow"];
const AWAITED_STUBS: [&str; 4] = ["newactivitystub", "newuntypedactivitystub", "newchildworkflowstub", "newuntypedchildworkflowstub"];
const STUBS: [&str; 5] =
    ["newnexusservicestub", "newuntypednexusservicestub", "newexternalworkflowstub", "newuntypedexternalworkflowstub", "newcontinueasnewstub"];
const VARIABLE_READERS: [&str; 3] = ["compact", "extract", "get_defined_vars"];
const EACH_VARIABLE: &str = "";

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Finding {
    pub construct: String,
    pub reason: String,
    pub file: String,
    pub line: u32,
    pub column: u32,
    pub start: u32,
    pub end: u32,
    pub chain: Vec<String>,
}

const FAMILIES: &[(&str, &[&str])] = &[
    (PROCESS, &["pcntl_", "posix_"]),
    (ENVIRONMENT, &["memory_get_"]),
    (INPUT_OUTPUT, &["file_"]),
    (NETWORK, &["curl_", "socket_", "stream_socket_", "dns_", "gethostby"]),
];

const FUNCTIONS: &[(&str, &[&str])] = &[
    (
        RANDOM,
        &[
            "rand",
            "mt_rand",
            "srand",
            "mt_srand",
            "random_int",
            "random_bytes",
            "shuffle",
            "array_rand",
            "str_shuffle",
            "uniqid",
            "lcg_value",
            "password_hash",
            "openssl_random_pseudo_bytes",
            "openssl_pkey_new",
            "openssl_seal",
            "openssl_public_encrypt",
            "openssl_pkcs7_encrypt",
            "openssl_cms_encrypt",
            "sodium_crypto_aead_aes256gcm_keygen",
            "sodium_crypto_aead_aegis128l_keygen",
            "sodium_crypto_aead_aegis256_keygen",
            "sodium_crypto_aead_chacha20poly1305_keygen",
            "sodium_crypto_aead_chacha20poly1305_ietf_keygen",
            "sodium_crypto_aead_xchacha20poly1305_ietf_keygen",
            "sodium_crypto_auth_keygen",
            "sodium_crypto_box_keypair",
            "sodium_crypto_box_seal",
            "sodium_crypto_core_ristretto255_random",
            "sodium_crypto_core_ristretto255_scalar_random",
            "sodium_crypto_generichash_keygen",
            "sodium_crypto_kdf_keygen",
            "sodium_crypto_kx_keypair",
            "sodium_crypto_secretbox_keygen",
            "sodium_crypto_secretstream_xchacha20poly1305_keygen",
            "sodium_crypto_secretstream_xchacha20poly1305_init_push",
            "sodium_crypto_shorthash_keygen",
            "sodium_crypto_sign_keypair",
            "sodium_crypto_stream_keygen",
            "sodium_crypto_stream_xchacha20_keygen",
            "sodium_crypto_pwhash_str",
            "sodium_crypto_pwhash_scryptsalsa208sha256_str",
            "sodium_crypto_ipcrypt_keygen",
            "sodium_crypto_ipcrypt_nd_keygen",
            "sodium_crypto_ipcrypt_ndx_keygen",
            "sodium_crypto_ipcrypt_pfx_keygen",
            "sodium_crypto_kem_keypair",
            "sodium_crypto_kem_mlkem768_keypair",
        ],
    ),
    (WALL_CLOCK, &["time", "microtime", "hrtime", "gettimeofday", "intlcal_get_now", "intlcal_create_instance"]),
    (SLEEP, &["sleep", "usleep", "time_nanosleep", "time_sleep_until"]),
    (PROCESS, &["exec", "shell_exec", "system", "passthru", "proc_open", "proc_close", "proc_get_status", "proc_terminate", "proc_nice", "popen", "pclose"]),
    (
        ENVIRONMENT,
        &[
            "getcwd",
            "get_current_user",
            "get_loaded_extensions",
            "get_extension_funcs",
            "get_included_files",
            "get_required_files",
            "get_resources",
            "get_resource_id",
            "get_defined_constants",
            "get_defined_functions",
            "get_declared_classes",
            "get_declared_interfaces",
            "get_declared_traits",
            "getenv",
            "putenv",
            "gethostname",
            "getlastmod",
            "getmygid",
            "getmyinode",
            "getmypid",
            "getmyuid",
            "getrusage",
            "get_cfg_var",
            "get_include_path",
            "ini_get",
            "ini_get_all",
            "php_ini_loaded_file",
            "php_ini_scanned_files",
            "php_uname",
            "php_sapi_name",
            "phpversion",
            "phpinfo",
            "phpcredits",
            "zend_version",
            "extension_loaded",
            "sys_getloadavg",
            "sys_get_temp_dir",
            "date_default_timezone_get",
            "locale_get_default",
            "localeconv",
            "nl_langinfo",
            "gc_enabled",
            "gc_status",
            "memory_reset_peak_usage",
        ],
    ),
    (
        SHARED_STATE,
        &[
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
    ),
    (
        INPUT_OUTPUT,
        &[
            "fopen",
            "fclose",
            "fgets",
            "fgetc",
            "fgetcsv",
            "fgetss",
            "fread",
            "fwrite",
            "fputs",
            "fputcsv",
            "fprintf",
            "vfprintf",
            "fscanf",
            "fpassthru",
            "fseek",
            "ftell",
            "feof",
            "fflush",
            "flock",
            "ftruncate",
            "fstat",
            "fsync",
            "fdatasync",
            "rewind",
            "file",
            "fileatime",
            "filectime",
            "filegroup",
            "fileinode",
            "filemtime",
            "fileowner",
            "fileperms",
            "filesize",
            "filetype",
            "stat",
            "lstat",
            "clearstatcache",
            "realpath",
            "realpath_cache_get",
            "realpath_cache_size",
            "is_dir",
            "is_executable",
            "is_file",
            "is_link",
            "is_readable",
            "is_uploaded_file",
            "is_writable",
            "is_writeable",
            "link",
            "linkinfo",
            "readlink",
            "symlink",
            "opendir",
            "readdir",
            "closedir",
            "rewinddir",
            "dir",
            "scandir",
            "glob",
            "mkdir",
            "rmdir",
            "touch",
            "copy",
            "rename",
            "unlink",
            "chmod",
            "chown",
            "chgrp",
            "lchown",
            "lchgrp",
            "move_uploaded_file",
            "readfile",
            "tempnam",
            "tmpfile",
            "disk_free_space",
            "disk_total_space",
            "diskfreespace",
            "hash_file",
            "hash_hmac_file",
            "hash_update_file",
            "hash_update_stream",
            "md5_file",
            "sha1_file",
            "parse_ini_file",
            "get_meta_tags",
            "getimagesize",
            "exif_read_data",
            "exif_imagetype",
            "exif_thumbnail",
            "mime_content_type",
            "finfo_file",
            "simplexml_load_file",
            "xmlwriter_open_uri",
            "stream_copy_to_stream",
            "stream_filter_append",
            "stream_filter_prepend",
            "stream_filter_register",
            "stream_filter_remove",
            "stream_get_contents",
            "stream_get_filters",
            "stream_get_line",
            "stream_get_meta_data",
            "stream_get_transports",
            "stream_get_wrappers",
            "stream_is_local",
            "stream_isatty",
            "stream_register_wrapper",
            "stream_resolve_include_path",
            "stream_select",
            "stream_set_blocking",
            "stream_set_chunk_size",
            "stream_set_read_buffer",
            "stream_set_timeout",
            "stream_set_write_buffer",
            "stream_supports_lock",
            "stream_wrapper_register",
            "stream_wrapper_restore",
            "stream_wrapper_unregister",
            "set_file_buffer",
            "gzopen",
            "gzclose",
            "gzeof",
            "gzfile",
            "gzgetc",
            "gzgets",
            "gzgetss",
            "gzpassthru",
            "gzputs",
            "gzread",
            "gzrewind",
            "gzseek",
            "gztell",
            "gzwrite",
            "readgzfile",
            "bzopen",
            "bzclose",
            "bzflush",
            "bzread",
            "bzwrite",
            "openssl_csr_export_to_file",
            "openssl_pkey_export_to_file",
            "openssl_pkcs12_export_to_file",
            "openssl_x509_export_to_file",
            "mysqli_connect",
            "finfo_open",
        ],
    ),
    (
        NETWORK,
        &[
            "fsockopen",
            "pfsockopen",
            "checkdnsrr",
            "getmxrr",
            "gethostbyaddr",
            "mail",
            "mb_send_mail",
            "get_headers",
            "getprotobyname",
            "getprotobynumber",
            "getservbyname",
            "getservbyport",
            "header",
            "headers_list",
            "headers_sent",
            "header_remove",
            "setcookie",
            "setrawcookie",
        ],
    ),
    (OUTPUT, &["printf", "vprintf", "var_dump", "error_log", "syslog", "openlog", "closelog"]),
    (IDENTITY, &["spl_object_id", "spl_object_hash"]),
];

fn function_reason(scan: &Scan, found: &Found, name: &str, list: Option<Arguments>) -> Option<&'static str> {
    let arguments = match list {
        Some(Arguments::List(args)) => args.len(),
        Some(Arguments::Array(items)) => items.len(),
        None => 0,
    };
    match name {
        "date" | "gmdate" | "idate" | "strftime" | "gmstrftime" if scan.missing_timestamp(list, 1) => Some(WALL_CLOCK),
        "getdate" | "localtime" if scan.missing_timestamp(list, 0) => Some(WALL_CLOCK),
        "strtotime" if missing(scan, list, 1, b"baseTimestamp") && !fixed_date(scan, found, list, b"datetime") => Some(WALL_CLOCK),
        "date_create" | "date_create_immutable" | "intlcal_from_date_time" if !fixed_date(scan, found, list, b"datetime") => Some(WALL_CLOCK),
        "mktime" | "gmmktime" if arguments < 6 => Some(WALL_CLOCK),
        "date_create_from_format" | "date_create_immutable_from_format" if list.is_none_or(|list| scan.uses_clock(list)) => Some(WALL_CLOCK),
        "print_r" | "var_export" if argument(list, 1, b"return").is_none_or(|value| value.is_false()) => Some(OUTPUT),
        _ => category(name),
    }
}

fn category(name: &str) -> Option<&'static str> {
    FAMILIES
        .iter()
        .find(|(_, prefixes)| prefixes.iter().any(|prefix| name.starts_with(prefix)))
        .or_else(|| FUNCTIONS.iter().find(|(_, names)| names.contains(&name)))
        .map(|(reason, _)| *reason)
}

pub fn outside_effect(name: &str) -> Option<&'static str> {
    category(name).filter(|reason| [SLEEP, INPUT_OUTPUT, NETWORK, PROCESS, OUTPUT, SHARED_STATE].contains(reason))
}

fn missing(scan: &Scan, list: Option<Arguments>, index: usize, name: &[u8]) -> bool {
    argument(list, index, name)
        .is_none_or(|arg| matches!(arg, cst::Expression::Literal(cst::Literal::Null(_))) || scan.constant(arg).is_some_and(|value| value.is_null()))
}

const CARBON: &[&str] =
    &["carbon\\carbon", "carbon\\carbonimmutable", "illuminate\\support\\carbon", "illuminate\\support\\facades\\date", "cake\\chronos\\chronos"];
const IDS: &[&str] = &[
    "symfony\\component\\uid\\ulid",
    "symfony\\component\\uid\\uuidv1",
    "symfony\\component\\uid\\uuidv4",
    "symfony\\component\\uid\\uuidv6",
    "symfony\\component\\uid\\uuidv7",
];
const GENERATORS: &[(&str, &[&str])] = &[
    ("illuminate\\support\\str", &["uuid", "uuid7", "ordereduuid", "ulid", "random", "password"]),
    ("ramsey\\uuid\\uuid", &["uuid1", "uuid2", "uuid4", "uuid6", "uuid7"]),
    ("symfony\\component\\uid\\uuid", &["v1", "v4", "v6", "v7"]),
    ("robinvdvleuten\\ulid\\ulid", &["generate", "fromtimestamp"]),
    ("ulid\\ulid", &["generate", "fromtimestamp"]),
    ("rhumsaa\\uuid\\uuid", &["uuid1", "uuid4"]),
    ("cake\\utility\\text", &["uuid"]),
    ("nette\\utils\\random", &["generate"]),
];

fn static_reason(scan: &Scan, found: &Found, class: &str, method: &str, list: Option<Arguments>) -> Option<&'static str> {
    let class = class.to_ascii_lowercase();
    let class = class.as_str();
    let method = method.to_ascii_lowercase();
    let method = method.as_str();
    if GENERATORS.iter().any(|(owner, methods)| *owner == class && methods.contains(&method)) || (IDS.contains(&class) && method == "generate") {
        return Some(RANDOM);
    }
    let carbon = CARBON.contains(&class);
    let clock = match method {
        "getnow" | "createinstance" if matches!(class, "intlcalendar" | "intlgregoriancalendar") => true,
        "fromdatetime" if matches!(class, "intlcalendar" | "intlgregoriancalendar") => !fixed_date(scan, found, list, b"datetime"),
        "createfromformat" | "rawcreatefromformat" if carbon || matches!(class, "datetime" | "datetimeimmutable") => {
            list.is_none_or(|list| scan.uses_clock(list))
        }
        "now" | "today" | "tomorrow" | "yesterday" | "createfromtime" | "createfromtimestring" | "createfromdate" if carbon => true,
        "parse" | "rawparse" | "parsefromlocale" | "make" | "construct" if carbon => !fixed_date(scan, found, list, b"time"),
        "create" | "createsafe" | "createstrict" | "createmidnightdate" if carbon => {
            let fields = [b"year".as_slice(), b"month", b"day", b"hour", b"minute", b"second"];
            let count = if method == "createmidnightdate" { 3 } else { 6 };
            fields[..count].iter().enumerate().any(|(i, name)| missing(scan, list, i, name)) && !fixed_date(scan, found, list, b"year")
        }
        _ => false,
    };
    clock.then_some(WALL_CLOCK)
}

fn variable_reason(name: &[u8]) -> Option<&'static str> {
    Some(match name {
        b"$_ENV" | b"$_SERVER" | b"$_GET" | b"$_POST" | b"$_COOKIE" | b"$_FILES" | b"$_SESSION" | b"$_REQUEST" => ENVIRONMENT,
        b"$GLOBALS" => SHARED_STATE,
        _ => return None,
    })
}

fn instance_reason(scan: &Scan, found: &Found, class: &str, arguments: Option<Arguments>) -> Option<&'static str> {
    match class.to_ascii_lowercase().as_str() {
        "datetime" | "datetimeimmutable" if !fixed_date(scan, found, arguments, b"datetime") => Some(WALL_CLOCK),
        name if CARBON.contains(&name) && !fixed_date(scan, found, arguments, b"time") => Some(WALL_CLOCK),
        "intlgregoriancalendar" if missing(scan, arguments, 2, b"dayOfMonth") => Some(WALL_CLOCK),
        name if IDS.contains(&name) && missing(scan, arguments, 0, b"uid") => Some(RANDOM),
        "random\\engine\\mt19937" | "random\\engine\\pcgoneseq128xslrr64" | "random\\engine\\xoshiro256starstar" if missing(scan, arguments, 0, b"seed") => {
            Some(RANDOM)
        }
        "directoryiterator"
        | "filesystemiterator"
        | "recursivedirectoryiterator"
        | "globiterator"
        | "splfileobject"
        | "spltempfileobject"
        | "pdo"
        | "mysqli"
        | "sqlite3"
        | "phar"
        | "phardata"
        | "soapclient" => Some(INPUT_OUTPUT),
        _ => None,
    }
}

#[derive(Clone, Copy)]
enum Arguments<'a> {
    List(&'a [cst::Argument<'a>]),
    Array(&'a [cst::ArrayElement<'a>]),
}

fn argument<'a>(list: Option<Arguments<'a>>, index: usize, name: &[u8]) -> Option<&'a cst::Expression<'a>> {
    match list? {
        Arguments::Array(items) => items.iter().enumerate().find_map(|(i, item)| match item {
            cst::ArrayElement::Value(item) if i == index => Some(item.value.unparenthesized()),
            cst::ArrayElement::KeyValue(item) if matches!(item.key, cst::Expression::Literal(cst::Literal::String(key)) if key.value == Some(name)) => {
                Some(item.value.unparenthesized())
            }
            _ => None,
        }),
        Arguments::List(args) => args.iter().enumerate().find_map(|(i, arg)| match arg {
            cst::Argument::Named(arg) if arg.name.value == name => Some(arg.value.unparenthesized()),
            cst::Argument::Positional(arg) if arg.ellipsis.is_some() => {
                argument(Some(Arguments::Array(arg.value.get_array_like_elements()?)), index.checked_sub(i)?, name)
            }
            cst::Argument::Positional(arg) if i == index => Some(arg.value.unparenthesized()),
            _ => None,
        }),
    }
}

fn assigned<'a>(value: &'a cst::Expression<'a>, found: &Found<'a>) -> &'a cst::Expression<'a> {
    match value.unparenthesized() {
        cst::Expression::Variable(cst::Variable::Direct(var)) => found.values.get(&text(var.name)).copied().unwrap_or(value),
        value => value,
    }
}

fn fixed_date(scan: &Scan, found: &Found, list: Option<Arguments>, parameter: &[u8]) -> bool {
    let Some(value) = argument(list, 0, parameter).and_then(|arg| scan.string(arg)) else { return false };
    let value = value.trim();
    if let Some(seconds) = value.strip_prefix('@') {
        return seconds.parse::<i64>().is_ok()
            || seconds
                .split_once('.')
                .is_some_and(|(whole, part)| whole.parse::<i64>().is_ok() && !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()));
    }
    let shape = value.to_ascii_uppercase().replace(|c: char| c.is_ascii_digit(), "0");
    let Some(time) = shape.strip_prefix("0000-00-00").and_then(|s| s.strip_prefix(['T', ' '])).and_then(|s| s.strip_prefix("00:00")) else { return false };
    let zone = match time.strip_prefix(":00") {
        Some(rest) => rest.strip_prefix(".0").map_or(rest, |s| s.trim_start_matches('0')),
        None => time,
    };
    match zone.trim() {
        "Z" | "UTC" | "GMT" | "+00:00" | "-00:00" | "+0000" | "-0000" => true,
        "" => {
            matches!(argument(list,1,b"timezone").and_then(|arg| scan.receiver(arg,found)), Some(Receiver::Class(class)) if class.eq_ignore_ascii_case("DateTimeZone"))
        }
        _ => false,
    }
}

#[derive(Clone, Copy)]
struct Place {
    line: u32,
    column: u32,
    start: u32,
    end: u32,
}

#[derive(Clone)]
struct Hit {
    construct: String,
    reason: &'static str,
    place: Place,
}

#[derive(Clone)]
enum Receiver {
    This,
    Self_,
    Static,
    Parent,
    Class(String),
    Property(String),
}

#[derive(Clone, Default)]
struct Supplied {
    case: Option<String>,
    side_effect: bool,
    count: usize,
    names: Vec<String>,
}

impl Supplied {
    fn from_list(list: Option<Arguments>) -> Self {
        let mut given = Self::default();
        match list {
            Some(Arguments::List(args)) => {
                for arg in args {
                    match arg {
                        cst::Argument::Named(arg) => given.names.push(text(arg.name.value)),
                        cst::Argument::Positional(arg) if arg.ellipsis.is_some() => {
                            if let Some(items) = arg.value.get_array_like_elements() {
                                let spread = Self::from_list(Some(Arguments::Array(items)));
                                given.count += spread.count;
                                given.names.extend(spread.names);
                            }
                        }
                        _ => given.count += 1,
                    }
                }
            }
            Some(Arguments::Array(items)) => {
                for item in items {
                    match item {
                        cst::ArrayElement::Value(_) => given.count += 1,
                        cst::ArrayElement::KeyValue(item) => match item.key {
                            cst::Expression::Literal(cst::Literal::String(key)) => given.names.push(text(key.value.unwrap_or_default())),
                            cst::Expression::Literal(cst::Literal::Integer(_)) => given.count += 1,
                            _ => {}
                        },
                        _ => {}
                    }
                }
            }
            None => {}
        }
        given
    }
}

#[derive(Clone)]
struct DefaultValue {
    index: usize,
    name: String,
    hits: Vec<Hit>,
    calls: Vec<Call>,
}

fn evaluate(project: &Project, expr: &Expr, owner: &str, depth: usize) -> Option<serde_json::Value> {
    if depth > 32 {
        return None;
    }
    match &expr.node {
        Node::Binary(Operator::Concat, left, right) => {
            Some((evaluate(project, left, owner, depth + 1)?.as_str()?.to_owned() + evaluate(project, right, owner, depth + 1)?.as_str()?).into())
        }
        Node::ClassConstant { class, name } if name != "class" => {
            let class = if class == "self" || class == "static" { owner } else { class };
            for unit in project.lineage(class).ok()? {
                if let Some(item) = unit.constants.iter().find(|item| item.name == *name) {
                    return evaluate(project, item.value.as_ref()?, &unit.name, depth + 1);
                }
            }
            None
        }
        _ => project.evaluate(expr, owner).ok(),
    }
}
#[derive(Clone)]
enum MethodName {
    Known(String),
    Late(Expr),
}

#[derive(Clone)]
enum Condition {
    Cases(Vec<String>, bool),
    ReturnedClosure,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Search {
    Replay,
    Returned,
    Effect,
}

#[derive(Clone)]
enum Call {
    Effect,
    Return(Vec<Call>, Option<Hit>),
    Replayed(Vec<Call>, Hit),
    Guard { test: Vec<Call>, branches: Vec<Call>, hit: Hit },
    Branch { condition: Condition, hits: Vec<Hit>, calls: Vec<Call> },
    Function { given: Supplied, name: String, fallback: Option<String>, callbacks: Vec<Call>, writes: Vec<Hit>, reason: Option<&'static str>, place: Place },
    External { class: String, hit: Hit },
    Promise { stub: Option<String>, hit: Hit },
    Handler(unbound_handler::Callback),
    Method { given: Supplied, receiver: Receiver, name: MethodName },
}

#[derive(Clone)]
struct Body {
    defaults: Vec<DefaultValue>,
    owner: Option<String>,
    method: String,
    name: String,
    file: String,
    attributes: Vec<String>,
    is_abstract: bool,
    is_private: bool,
    hits: Vec<Hit>,
    calls: Vec<Call>,
}

struct Unit {
    name: String,
    parent: Option<String>,
    traits: Vec<String>,
    adaptations: HashMap<String, (Option<String>, String)>,
    interfaces: Vec<String>,
    methods: Vec<Rc<Body>>,
    concrete: HashMap<String, Rc<Body>>,
    properties: HashMap<String, Option<String>>,
    stubs: HashMap<String, bool>,
}

#[derive(Default)]
struct Parsed {
    units: Vec<Unit>,
    functions: Vec<Body>,
}

enum Callback<'arena> {
    Bound(Vec<Hit>, Vec<Call>),
    ByReference(&'arena cst::Expression<'arena>),
}

#[derive(Default)]
struct Found<'arena> {
    stubs: HashMap<String, bool>,
    promises: Vec<(String, Call)>,
    result: Option<u32>,
    values: HashMap<String, &'arena cst::Expression<'arena>>,
    callbacks: HashMap<String, Callback<'arena>>,
    stored: Vec<(String, Found<'arena>)>,
    references: HashMap<String, String>,
    hits: Vec<Hit>,
    calls: Vec<Call>,
}

#[derive(Clone, Copy)]
struct Scan<'a> {
    index: &'a Arc<ProjectIndex>,
    file: &'a File,
    names: &'a ResolvedNames<'a>,
    path: &'a str,
    owner: Option<&'a str>,
    parameters: Option<&'a cst::FunctionLikeParameterList<'a>>,
    is_callback: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ClassFinding {
    pub class: String,
    #[serde(flatten)]
    pub finding: Finding,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unreadable {
    pub file: String,
    pub line: u32,
    pub message: String,
}

pub fn lint_project(directory: &Path) -> Result<(Vec<ClassFinding>, Vec<Unreadable>)> {
    let project = Project::open(directory)?;
    let mut findings = vec![];
    let mut unreadable = vec![];
    let mut reported = HashSet::new();
    for (class, (file, refused)) in project.workflows()? {
        let refused_at = match &refused {
            Some(Error::Unsupported { line, .. }) => Some(*line),
            _ => None,
        };
        match refused.map_or_else(|| caught(|| project.lint(&class)), Err) {
            Ok(items) => {
                for finding in items {
                    if reported.insert((finding.file.clone(), finding.line, finding.construct.clone())) {
                        findings.push(ClassFinding { class: class.clone(), finding });
                    }
                }
            }
            Err(error) => {
                let line = match refused_at {
                    Some(line) => line,
                    None => project.class(&class).map_or(1, |class| class.line),
                };
                let message = format!("{}.", error.to_string().trim_end_matches('.'));
                unreadable.push(Unreadable { file: file.to_string_lossy().into_owned(), line, message });
            }
        }
    }

    Ok((findings, unreadable))
}

pub fn lint(directory: &Path, workflow: &str) -> Result<Vec<Finding>> {
    let project = Project::open(directory)?;
    project.declared_once(workflow)?;
    accept_sdk(&project)?;
    let mut index = Index { project: &project, directory, units: HashMap::new(), members: HashMap::new(), functions: HashMap::new(), parsed: HashSet::new() };
    index.read_function_files()?;
    let mut queue = VecDeque::new();
    let mut seen = HashSet::new();
    for body in index.roots(workflow)? {
        queue.push_back((Some(workflow.to_string()), body.clone(), vec![body.name.clone()], Supplied::default()));
    }
    let mut findings = vec![];
    let mut reported = HashSet::new();
    while let Some((receiver, body, chain, given)) = queue.pop_front() {
        let defaults: Vec<_> = body.defaults.iter().filter(|default| default.index >= given.count && !given.names.contains(&default.name)).collect();
        if !seen.insert((
            receiver.clone(),
            given.case.clone(),
            given.side_effect,
            body.owner.clone(),
            body.name.clone(),
            defaults.iter().map(|d| d.index).collect::<Vec<_>>(),
        )) {
            continue;
        }
        let mut hits: Vec<(Place, String, &str)> =
            body.hits.iter().chain(defaults.iter().flat_map(|d| &d.hits)).map(|hit| (hit.place, hit.construct.clone(), hit.reason)).collect();
        let mut targets = vec![];
        let mut calls: VecDeque<_> = defaults.iter().flat_map(|d| &d.calls).chain(&body.calls).collect();
        while let Some(call) = calls.pop_front() {
            match call {
                Call::Effect | Call::Return(_, None) => {}
                Call::Return(_, Some(_)) if chain.len() > 1 => {}
                Call::Return(sources, Some(hit)) | Call::Replayed(sources, hit) => {
                    if index.has(receiver.as_deref(), body.owner.as_deref(), sources, Search::Replay, &mut HashSet::new())? {
                        hits.push((hit.place, hit.construct.clone(), hit.reason));
                    }
                }
                Call::Guard { test, branches, hit } => {
                    if index.has(receiver.as_deref(), body.owner.as_deref(), test, Search::Replay, &mut HashSet::new())?
                        && index.has(receiver.as_deref(), body.owner.as_deref(), branches, Search::Effect, &mut HashSet::new())?
                    {
                        hits.push((hit.place, hit.construct.clone(), hit.reason));
                    }
                    for nested in branches.iter().rev() {
                        calls.push_front(nested);
                    }
                }
                Call::Branch { condition, hits: branch, calls: nested } => {
                    let reached = match condition {
                        Condition::Cases(cases, default) => given.case.as_ref().is_none_or(|case| cases.contains(case) != *default),
                        Condition::ReturnedClosure => !given.side_effect,
                    };
                    if reached {
                        hits.extend(branch.iter().map(|hit| (hit.place, hit.construct.clone(), hit.reason)));
                        calls.extend(nested);
                    }
                }
                Call::Function { given, name, fallback, callbacks, writes, reason, place } => match index.functions.get(name) {
                    Some(function) => targets.push(((None, function.clone()), given)),
                    None => {
                        for callback in callbacks.iter().rev() {
                            calls.push_front(callback);
                        }
                        for hit in writes {
                            hits.push((hit.place, hit.construct.clone(), hit.reason));
                        }
                        let built_in = fallback.as_deref().unwrap_or(name);
                        if let Some(reason) = *reason {
                            hits.push((*place, format!("{built_in}()"), reason));
                        }
                    }
                },
                Call::External { class, hit } => {
                    if index.unit(class)?.is_none() {
                        hits.push((hit.place, hit.construct.clone(), hit.reason));
                    }
                }
                Call::Promise { stub, hit } => {
                    let is_promise = match (stub, &receiver) {
                        (None, _) => true,
                        (Some(stub), Some(class)) => index.lineage(class)?.iter().any(|unit| unit.stubs.get(stub) == Some(&true)),
                        (Some(_), None) => false,
                    };
                    if is_promise {
                        hits.push((hit.place, hit.construct.clone(), hit.reason));
                    }
                }
                Call::Handler(callback) => {
                    if let Some(hit) = unbound_handler::unbound(&mut index, workflow, receiver.as_deref(), body.owner.as_deref(), callback)? {
                        hits.push((hit.place, hit.construct, hit.reason));
                    }
                }
                Call::Method { given, receiver: kind, name } => {
                    let resolved;
                    let name = match name {
                        MethodName::Known(name) => name.as_str(),
                        MethodName::Late(expr) => {
                            resolved = receiver.as_deref().and_then(|class| evaluate(&project, expr, class, 0));
                            resolved.as_ref().and_then(|value| value.as_str()).unwrap_or("*")
                        }
                    };
                    if name == "*" {
                        let class = match (kind, &receiver) {
                            (Receiver::Class(class), _) => Some(class.clone()),
                            (Receiver::Property(key), Some(owner)) => index.property(owner, key)?.flatten(),
                            _ => receiver.clone(),
                        };
                        if let Some(class) = class {
                            for unit in index.lineage(&class)? {
                                for method in unit.methods.iter().map(|body| &body.method).chain(unit.adaptations.keys()) {
                                    if !method.starts_with('$')
                                        && let Some(target) = index.target(receiver.as_deref(), body.owner.as_deref(), kind, method)?
                                    {
                                        targets.push((target, given));
                                    }
                                }
                            }
                        }
                    } else if let Some(target) = index.target(receiver.as_deref(), body.owner.as_deref(), kind, name)? {
                        targets.push((target, given));
                    }
                }
            }
        }
        hits.sort_by_key(|(place, _, _)| place.start);
        for (place, construct, reason) in hits {
            if reported.insert((body.file.clone(), place.line, construct.clone())) {
                let Place { line, column, start, end } = place;
                findings.push(Finding { construct, reason: reason.into(), file: body.file.clone(), line, column, start, end, chain: chain.clone() });
            }
        }
        for ((receiver, target), given) in targets {
            let mut next = chain.clone();
            next.push(target.name.clone());
            queue.push_back((receiver, target, next, given.clone()));
        }
    }
    let unsafe_data = caught(|| {
        let handlers = message_methods(&project, workflow)?;
        Ok([lost_messages(&project, workflow, &handlers)?, stale_locks(&project, workflow, &handlers)?].concat())
    });
    for finding in unsafe_data.unwrap_or_default() {
        let source = std::fs::read(directory.join(&finding.file))?;
        let line = source[..finding.start as usize].rsplit(|&byte| byte == b'\n').next().unwrap_or_default();
        findings.push(Finding { column: line.len() as u32 + 1, ..finding });
    }

    Ok(findings)
}

struct Index<'a> {
    project: &'a Project,
    directory: &'a Path,
    units: HashMap<String, Option<Rc<Unit>>>,
    members: HashMap<String, Option<Rc<Unit>>>,
    functions: HashMap<String, Rc<Body>>,
    parsed: HashSet<PathBuf>,
}

impl Index<'_> {
    fn read_function_files(&mut self) -> Result<()> {
        let path = self.directory.join("composer.json");
        let manifest: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path)?).map_err(|error| Error::Project(format!("Unable to read {}: {error}.", path.display())))?;
        for section in ["autoload", "autoload-dev"] {
            for file in manifest[section]["files"].as_array().into_iter().flatten().filter_map(|file| file.as_str()) {
                self.read(&self.directory.join(file))?;
            }
        }

        Ok(())
    }

    fn read(&mut self, path: &Path) -> Result<()> {
        if !self.parsed.insert(path.to_path_buf()) {
            return Ok(());
        }
        let shown = path.strip_prefix(self.directory).unwrap_or(path).display().to_string();
        let parsed = parse(&self.project.index(), path, &shown)?;
        for unit in parsed.units {
            self.units.insert(unit.name.to_ascii_lowercase(), Some(Rc::new(unit)));
        }
        for function in parsed.functions {
            self.functions.insert(function.name.to_ascii_lowercase(), Rc::new(function));
        }

        Ok(())
    }

    fn unit(&mut self, name: &str) -> Result<Option<Rc<Unit>>> {
        let key = name.to_ascii_lowercase();
        if !self.units.contains_key(&key)
            && let Some(path) = self.project.own_path(name)?
        {
            self.read(&path)?;
        }

        Ok(self.units.entry(key).or_insert(None).clone())
    }

    fn member(&mut self, name: &str) -> Result<Option<Rc<Unit>>> {
        if let Some(unit) = self.unit(name)? {
            return Ok(Some(unit));
        }
        let key = name.to_ascii_lowercase();
        if !self.members.contains_key(&key)
            && let Some(path) = self.project.path(name)?
        {
            let shown = path.strip_prefix(self.directory).unwrap_or(&path).display().to_string();
            for unit in parse(&self.project.index(), &path, &shown)?.units {
                self.members.insert(unit.name.to_ascii_lowercase(), Some(Rc::new(unit)));
            }
        }

        Ok(self.members.entry(key).or_insert(None).clone())
    }

    fn lineage(&mut self, name: &str) -> Result<Vec<Rc<Unit>>> {
        self.ancestors(name, Self::unit)
    }

    fn ancestors(&mut self, name: &str, find: fn(&mut Self, &str) -> Result<Option<Rc<Unit>>>) -> Result<Vec<Rc<Unit>>> {
        let mut result: Vec<Rc<Unit>> = vec![];
        let mut queue = VecDeque::from([name.to_string()]);
        while let Some(name) = queue.pop_front() {
            if let Some(unit) = find(self, &name)?.filter(|unit| !result.iter().any(|other| Rc::ptr_eq(other, unit))) {
                queue.extend(unit.traits.iter().chain(&unit.parent).chain(&unit.interfaces).cloned());
                result.push(unit);
            }
        }

        Ok(result)
    }

    fn roots(&mut self, workflow: &str) -> Result<Vec<Rc<Body>>> {
        if self.unit(workflow)?.is_none() {
            return Err(Error::Project(format!("The class {workflow} does not exist.")));
        }
        let mut names = vec![CONSTRUCTOR.to_string()];
        let mut seen = HashSet::from([CONSTRUCTOR.to_ascii_lowercase()]);
        let mut has_workflow_method = false;
        for unit in self.ancestors(workflow, Self::member)? {
            for method in &unit.methods {
                let handler = method.attributes.iter().filter(|attribute| HANDLERS.contains(&attribute.as_str()));
                let handler: Vec<_> = handler.collect();
                has_workflow_method |= handler.iter().any(|attribute| *attribute == WORKFLOW_METHOD);
                if !handler.is_empty() && seen.insert(method.method.to_ascii_lowercase()) {
                    names.push(method.method.clone());
                }
            }
        }
        if !has_workflow_method {
            return Err(Error::Project(format!(
                "The class {workflow} has no workflow method. Give a class with a method that has the attribute #[Temporal\\Workflow\\WorkflowMethod]."
            )));
        }
        let mut roots = vec![];
        for name in names {
            roots.extend(self.resolve(workflow, &name)?);
        }

        Ok(roots)
    }

    fn resolve(&mut self, class: &str, method: &str) -> Result<Option<Rc<Body>>> {
        let project = self.project;
        project.visit(class, || extends_itself(class), || self.declared(class, method))
    }

    fn declared(&mut self, class: &str, method: &str) -> Result<Option<Rc<Body>>> {
        match self.unit(class)? {
            Some(unit) => self.resolve_in(&unit, method),
            None => Ok(None),
        }
    }

    fn inherited(&mut self, class: &str, method: &str) -> Result<Option<Rc<Body>>> {
        let project = self.project;
        project.visit(
            class,
            || extends_itself(class),
            || match self.member(class)? {
                Some(member) => self.resolve_in(&member, method),
                None => Ok(None),
            },
        )
    }

    fn resolve_in(&mut self, unit: &Unit, method: &str) -> Result<Option<Rc<Body>>> {
        if let Some(body) = unit.concrete.get(&method.to_ascii_lowercase()) {
            return Ok(Some(body.clone()));
        }
        let adaptation = unit.adaptations.get(&method.to_ascii_lowercase());
        let original = adaptation.map_or(method, |(_, name)| name.as_str());
        let preferred = adaptation.and_then(|(class, _)| class.as_ref()).or_else(|| unit.adaptations.get(&original.to_ascii_lowercase())?.0.as_ref());
        for name in &unit.traits {
            if preferred.is_some_and(|class| !class.eq_ignore_ascii_case(name)) {
                continue;
            }
            if let Some(mut body) = self.inherited(name, original)? {
                Rc::make_mut(&mut body).owner = Some(unit.name.clone());
                return Ok(Some(body));
            }
        }
        if let Some(parent) = &unit.parent {
            return self.inherited(parent, method);
        }

        Ok(None)
    }

    fn property(&mut self, class: &str, name: &str) -> Result<Option<Option<String>>> {
        Ok(self.lineage(class)?.iter().find_map(|unit| unit.properties.get(name).cloned()))
    }

    fn has(
        &mut self,
        receiver: Option<&str>,
        owner: Option<&str>,
        calls: &[Call],
        search: Search,
        seen: &mut HashSet<(Option<String>, String)>,
    ) -> Result<bool> {
        for call in calls {
            let target = match call {
                Call::Effect if search == Search::Effect => return Ok(true),
                Call::Replayed(..) => continue,
                Call::Return(inputs, _) => {
                    if search == Search::Effect || (search == Search::Returned && self.has(receiver, owner, inputs, Search::Replay, seen)?) {
                        return Ok(true);
                    }
                    continue;
                }
                Call::Guard { branches, .. } | Call::Branch { calls: branches, .. } => {
                    if self.has(receiver, owner, branches, search, seen)? {
                        return Ok(true);
                    }
                    continue;
                }
                _ if search == Search::Returned => continue,
                Call::Method { receiver: kind, name: MethodName::Known(name), .. } => {
                    if let Receiver::Class(class) = kind
                        && class.eq_ignore_ascii_case(WORKFLOW)
                    {
                        let method = name.to_ascii_lowercase();
                        if (search == Search::Replay && method == "isreplaying")
                            || (search == Search::Effect
                                && matches!(
                                    method.as_str(),
                                    "timer"
                                        | "awaitwithtimeout"
                                        | "getversion"
                                        | "sideeffect"
                                        | "continueasnew"
                                        | "executeactivity"
                                        | "executechildworkflow"
                                        | "executenexusoperation"
                                        | "upsertmemo"
                                        | "upsertsearchattributes"
                                        | "upserttypedsearchattributes"
                                        | "uuid"
                                        | "uuid4"
                                        | "uuid7"
                                ))
                        {
                            return Ok(true);
                        }
                        continue;
                    }
                    if search == Search::Effect
                        && let (Receiver::Property(key), Some(class)) = (kind, receiver)
                        && self.lineage(class)?.iter().any(|unit| unit.stubs.contains_key(key))
                    {
                        return Ok(true);
                    }
                    self.target(receiver, owner, kind, name)?
                }
                Call::Function { name, .. } => self.functions.get(name).map(|body| (None, body.clone())),
                _ => None,
            };
            if let Some((class, body)) = target
                && seen.insert((class.clone(), body.name.clone()))
            {
                let next = if search == Search::Replay { Search::Returned } else { search };
                if self.has(class.as_deref(), body.owner.as_deref(), &body.calls, next, seen)? {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    fn target(&mut self, receiver: Option<&str>, owner: Option<&str>, kind: &Receiver, method: &str) -> Result<Option<(Option<String>, Rc<Body>)>> {
        let class = match (kind, receiver) {
            (Receiver::This | Receiver::Self_, Some(receiver)) => {
                if let Some(owner) = owner
                    && !method.starts_with('$')
                {
                    let target = self.resolve(owner, method)?;
                    if matches!(kind, Receiver::Self_)
                        || owner == receiver
                        || target.as_ref().is_some_and(|body| body.is_private && body.owner.as_deref() == Some(owner))
                    {
                        return Ok(target.map(|body| (Some(receiver.to_string()), body)));
                    }
                }
                receiver.to_string()
            }
            (Receiver::Static, Some(receiver)) => receiver.to_string(),
            (Receiver::Class(class), _) => class.clone(),
            (Receiver::Property(property), Some(receiver)) => match self.property(receiver, property)?.flatten() {
                Some(class) => class,
                None => return Ok(None),
            },
            (Receiver::Parent, _) => {
                let parent = match owner {
                    Some(owner) => self.unit(owner)?.and_then(|unit| unit.parent.clone()),
                    None => None,
                };
                let Some(parent) = parent else {
                    return Ok(None);
                };
                let Some(member) = self.member(&parent)? else {
                    return Ok(None);
                };
                return Ok(self.resolve_in(&member, method)?.map(|body| (receiver.map(str::to_string), body)));
            }
            _ => return Ok(None),
        };

        let method = match method.strip_prefix('$') {
            Some(property) if !property.ends_with("()") && self.property(&class, property)?.is_none() => "__get",
            _ => method,
        };
        Ok(self.resolve(&class, method)?.map(|body| (Some(class), body)))
    }
}

fn parse(index: &Arc<ProjectIndex>, path: &Path, shown: &str) -> Result<Parsed> {
    let content = std::fs::read(path).map_err(|error| Error::Project(format!("Unable to read {}: {error}.", path.display())))?;
    let arena = LocalArena::new();
    let file = File::ephemeral(shown.as_bytes().to_vec().into(), content.into());
    let program = parse_file(&arena, &file);
    crate::parser::readable(program, &file, shown)?;
    let names = NameResolver::new(&arena).resolve(program);
    let mut parsed = Parsed::default();
    Walker::<Parsed>::walk_program(
        &Scan { index, file: &file, names: &names, path: shown, owner: None, parameters: None, is_callback: false },
        program,
        &mut parsed,
    );

    Ok(parsed)
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).trim_start_matches('\\').to_string()
}

impl<'a> Scan<'a> {
    fn string(&self, value: &cst::Expression) -> Option<String> {
        match value.unparenthesized() {
            cst::Expression::Literal(cst::Literal::String(s)) => Some(String::from_utf8_lossy(s.value?).into_owned()),
            cst::Expression::Binary(binary) if binary.operator.is_concatenation() => Some(self.string(binary.lhs)? + &self.string(binary.rhs)?),
            value => self.constant(value)?.as_str().map(str::to_owned),
        }
    }

    fn constant(&self, value: &cst::Expression) -> Option<serde_json::Value> {
        if let cst::Expression::Access(cst::Access::Property(access)) = value
            && matches!(&access.property,cst::ClassLikeMemberSelector::Identifier(name) if name.value==b"value")
            && self.case_name(access.object).is_some()
        {
            return self.constant(access.object.unparenthesized());
        }
        if let cst::Expression::ArrayAccess(access) = value {
            let array = self.constant(access.array.unparenthesized())?;
            let key = self.scalar(access.index)?;
            return match key {
                serde_json::Value::String(name) => array.get(&name).cloned(),
                serde_json::Value::Number(number) => array.get(usize::try_from(number.as_u64()?).ok()?).or_else(|| array.get(number.to_string())).cloned(),
                _ => None,
            };
        }
        let cst::Expression::Access(cst::Access::ClassConstant(access)) = value else { return None };
        let cst::ClassLikeConstantSelector::Identifier(name) = &access.constant else { return None };
        let (_, class) = self.class_receiver(access.class)?;
        if name.value == b"class" {
            return Some(class.into());
        }
        let at = At { file: self.path.into(), line: self.line(access), span: 0..0 };
        let node = Node::ClassConstant { class, name: text(name.value) };
        evaluate(&Project::from_index(Arc::clone(self.index)), &Expr { at, node }, self.owner.unwrap_or_default(), 0)
    }

    fn scalar(&self, value: &cst::Expression) -> Option<serde_json::Value> {
        match value.unparenthesized() {
            cst::Expression::Binary(binary) if !binary.operator.is_concatenation() => {
                let left = self.scalar(binary.lhs)?.as_i64()?;
                let right = self.scalar(binary.rhs)?.as_i64()?;
                match binary.operator {
                    cst::BinaryOperator::Addition(_) => left.checked_add(right),
                    cst::BinaryOperator::Subtraction(_) => left.checked_sub(right),
                    cst::BinaryOperator::Multiplication(_) => left.checked_mul(right),
                    cst::BinaryOperator::Modulo(_) => left.checked_rem(right),
                    _ => None,
                }
                .map(Into::into)
            }
            cst::Expression::Literal(cst::Literal::Integer(item)) => Some(item.value?.into()),
            cst::Expression::Literal(cst::Literal::Float(item)) => Some(item.value.0.into()),
            cst::Expression::UnaryPrefix(item) if matches!(item.operator, cst::UnaryPrefixOperator::Negation(_)) => {
                Some(self.scalar(item.operand)?.as_i64()?.checked_neg()?.into())
            }
            cst::Expression::Literal(cst::Literal::True(_)) => Some(true.into()),
            cst::Expression::Literal(cst::Literal::False(_)) => Some(false.into()),
            cst::Expression::Literal(cst::Literal::Null(_)) => Some(serde_json::Value::Null),
            cst::Expression::Access(cst::Access::ClassConstant(_)) => self.constant(value.unparenthesized()),
            value => self.string(value).map(Into::into),
        }
    }

    fn missing_timestamp(&self, list: Option<Arguments>, index: usize) -> bool {
        if let Some(value) = argument(list, index, b"timestamp") {
            return matches!(value, cst::Expression::Literal(cst::Literal::Null(_))) || self.constant(value).is_some_and(|value| value.is_null());
        }
        if let Some(Arguments::List(args)) = list {
            for (i, arg) in args.iter().enumerate() {
                if let cst::Argument::Positional(arg) = arg
                    && arg.ellipsis.is_some()
                    && i <= index
                    && let Some(array) = self.constant(arg.value.unparenthesized())
                {
                    return array.get(index - i).or_else(|| array.get("timestamp")).is_none_or(|value| value.is_null());
                }
            }
        }
        true
    }

    fn uses_clock(&self, list: Arguments) -> bool {
        let Some(format) = argument(Some(list), 0, b"format").and_then(|value| self.string(value)) else { return false };
        let mut fields = String::new();
        let mut chars = format.chars();
        while let Some(ch) = chars.next() {
            match ch {
                '\\' => {
                    chars.next();
                }
                '!' | '|' | 'U' => return false,
                _ => fields.push(ch),
            }
        }
        !fields.contains(['Y', 'y', 'X', 'x'])
            || !fields.contains(['m', 'n', 'F', 'M'])
            || !fields.contains(['d', 'j'])
            || !fields.contains(['H', 'G', 'h', 'g'])
            || !fields.contains('i')
            || !fields.contains('s')
    }

    fn line(&self, node: &impl HasSpan) -> u32 {
        self.file.line_number(node.span().start.offset) + 1
    }

    fn place(&self, node: &impl HasSpan) -> Place {
        let span = node.span();
        Place { line: self.line(node), column: self.file.column_number(span.start.offset) + 1, start: span.start.offset, end: span.end.offset }
    }

    fn source(&self, node: &impl HasSpan) -> String {
        let span = node.span();
        String::from_utf8_lossy(&self.file.contents[span.start.offset as usize..span.end.offset as usize]).into_owned()
    }

    fn class_name(&self, identifier: &cst::Identifier) -> String {
        text(self.names.resolve(identifier).unwrap_or_else(|| identifier.value()))
    }

    fn attributes(&self, lists: &cst::Sequence<cst::AttributeList>) -> Vec<String> {
        lists.iter().flat_map(|list| list.attributes.iter()).map(|attribute| self.class_name(&attribute.name)).collect()
    }

    fn body(&self, method: &str, attributes: Vec<String>, found: Found, is_abstract: bool) -> Body {
        Body {
            defaults: vec![],
            owner: self.owner.map(str::to_string),
            method: method.to_string(),
            name: match self.owner {
                Some(owner) => format!("{owner}::{method}"),
                None => method.to_string(),
            },
            file: self.path.to_string(),
            attributes,
            is_abstract,
            is_private: false,
            hits: found.hits,
            calls: found.calls,
        }
    }

    fn defaults(&self, parameters: &cst::FunctionLikeParameterList) -> Vec<DefaultValue> {
        parameters
            .parameters
            .iter()
            .enumerate()
            .filter_map(|(index, parameter)| {
                let default = parameter.default_value.as_ref()?;
                let mut found = Found::default();
                self.walk_expression(default.value, &mut found);
                Some(DefaultValue { index, name: text(&parameter.variable.name[1..]), hits: found.hits, calls: found.calls })
            })
            .collect()
    }

    fn unit(
        &self,
        name: &cst::LocalIdentifier,
        parent: Option<String>,
        interfaces: Vec<String>,
        members: &cst::Sequence<cst::ClassLikeMember>,
        parsed: &mut Parsed,
    ) {
        let name = text(self.names.get(name));
        let scan = Scan { owner: Some(&name), ..*self };
        let mut unit = Unit {
            name: name.clone(),
            parent,
            traits: vec![],
            adaptations: HashMap::new(),
            interfaces,
            methods: vec![],
            concrete: HashMap::new(),
            properties: HashMap::new(),
            stubs: HashMap::new(),
        };
        for member in members.iter() {
            match member {
                cst::ClassLikeMember::Method(method) => {
                    let scan = Scan { parameters: Some(&method.parameter_list), ..scan };
                    let mut found = Found::default();
                    for parameter in method.parameter_list.parameters.iter() {
                        if !parameter.modifiers.is_empty() {
                            let class = parameter.hint.as_ref().and_then(|hint| self.hint(hint));
                            unit.properties.insert(String::from_utf8_lossy(&parameter.variable.name[1..]).into_owned(), class);
                        }
                    }
                    if let cst::MethodBody::Concrete(block) = &method.body {
                        scan.walk_block(block, &mut found);
                        scan.report_unread(&method.parameter_list, block, &mut found);
                    }
                    unit.stubs.extend(found.stubs.drain());
                    for (property, callback) in found.stored.drain(..) {
                        unit.methods.push(Rc::new(scan.body(&property, vec![], callback, false)));
                    }
                    let attributes = self.attributes(&method.attribute_lists);
                    let is_abstract = matches!(method.body, cst::MethodBody::Abstract(_));
                    let mut body = scan.body(&String::from_utf8_lossy(method.name.value), attributes, found, is_abstract);
                    body.defaults = scan.defaults(&method.parameter_list);
                    body.is_private = method.modifiers.iter().any(|modifier| matches!(modifier, cst::Modifier::Private(_)));
                    unit.methods.push(Rc::new(body));
                }
                cst::ClassLikeMember::Property(property) => {
                    let (hint, items) = match property {
                        cst::Property::Plain(plain) => (&plain.hint, plain.items.iter().collect::<Vec<_>>()),
                        cst::Property::Hooked(hooked) => (&hooked.hint, vec![&hooked.item]),
                    };
                    for item in items {
                        let variable = match item {
                            cst::PropertyItem::Abstract(item) => &item.variable,
                            cst::PropertyItem::Concrete(item) => &item.variable,
                        };
                        if matches!(property, cst::Property::Hooked(_)) {
                            let mut found = Found::default();
                            scan.walk_property(property, &mut found);
                            unit.methods.push(Rc::new(scan.body(&String::from_utf8_lossy(variable.name), vec![], found, false)));
                        }
                        let class = hint.as_ref().and_then(|hint| self.hint(hint));
                        unit.properties.insert(String::from_utf8_lossy(&variable.name[1..]).into_owned(), class);
                    }
                }
                cst::ClassLikeMember::TraitUse(used) => {
                    unit.traits.extend(used.trait_names.iter().map(|name| self.class_name(name)));
                    let cst::TraitUseSpecification::Concrete(spec) = &used.specification else { continue };
                    let source = |reference: &cst::Identifier| {
                        let name = used.trait_names.iter().find(|item| item.value().eq_ignore_ascii_case(reference.value()));
                        self.class_name(name.unwrap_or(reference))
                    };
                    for rule in spec.adaptations.iter() {
                        let (alias, source, method) = match rule {
                            cst::TraitUseAdaptation::Precedence(rule) => {
                                let original = &rule.method_reference;
                                (&original.method_name, Some(source(&original.trait_name)), &original.method_name)
                            }
                            cst::TraitUseAdaptation::Alias(rule) => {
                                let Some(alias) = &rule.alias else { continue };
                                match &rule.method_reference {
                                    cst::TraitUseMethodReference::Identifier(method) => (alias, None, method),
                                    cst::TraitUseMethodReference::Absolute(original) => (alias, Some(source(&original.trait_name)), &original.method_name),
                                }
                            }
                        };
                        unit.adaptations.insert(text(alias.value).to_ascii_lowercase(), (source, text(method.value)));
                    }
                }
                _ => {}
            }
        }
        for body in unit.methods.iter().filter(|body| !body.is_abstract) {
            unit.concrete.entry(body.method.to_ascii_lowercase()).or_insert_with(|| body.clone());
        }
        parsed.units.push(unit);
    }

    fn hint(&self, hint: &cst::Hint) -> Option<String> {
        match hint {
            cst::Hint::Identifier(identifier) => Some(self.class_name(identifier)),
            cst::Hint::Nullable(inner) => self.hint(inner.hint),
            _ => None,
        }
    }

    fn case_name(&self, value: &cst::Expression) -> Option<String> {
        let cst::Expression::Access(cst::Access::ClassConstant(access)) = value.unparenthesized() else { return None };
        let cst::ClassLikeConstantSelector::Identifier(name) = &access.constant else { return None };
        let (_, class) = self.class_receiver(access.class)?;
        let name = text(name.value);
        let unit = Project::from_index(Arc::clone(self.index)).find(&class).ok()??;
        unit.constants.iter().any(|item| item.is_case && item.name == name).then(|| format!("{class}::{name}"))
    }

    fn receiver(&self, object: &cst::Expression, found: &Found) -> Option<Receiver> {
        match assigned(object, found) {
            cst::Expression::Access(cst::Access::ClassConstant(access)) => return Some(self.class_receiver(access.class)?.0),
            cst::Expression::Instantiation(item) => return Some(self.constructed(item.class, found)?.0),
            _ => {}
        }
        match object {
            cst::Expression::Parenthesized(inner) => self.receiver(inner.expression, found),
            cst::Expression::Variable(cst::Variable::Direct(variable)) if self.owner.is_some() && variable.name == b"$this" => Some(Receiver::This),
            cst::Expression::Variable(cst::Variable::Direct(variable)) => {
                let parameter = self.parameters?.parameters.iter().find(|parameter| parameter.variable.name == variable.name)?;
                self.hint(parameter.hint.as_ref()?).map(Receiver::Class)
            }
            cst::Expression::Access(cst::Access::Property(access)) => match (self.receiver(access.object, found)?, &access.property) {
                (Receiver::This, cst::ClassLikeMemberSelector::Identifier(name)) => Some(Receiver::Property(String::from_utf8_lossy(name.value).into_owned())),
                _ => None,
            },
            _ => None,
        }
    }

    fn constructed(&self, class: &cst::Expression, found: &Found) -> Option<(Receiver, String)> {
        self.class_receiver(class).or_else(|| {
            let name = self.string(assigned(class, found))?;
            let name = name.trim_start_matches('\\').to_owned();
            Some((Receiver::Class(name.clone()), name))
        })
    }

    fn class_receiver(&self, class: &cst::Expression) -> Option<(Receiver, String)> {
        match class {
            cst::Expression::Identifier(identifier) => {
                let name = self.class_name(identifier);
                Some((Receiver::Class(name.clone()), name))
            }
            cst::Expression::Self_(_) => Some((Receiver::Self_, self.owner?.to_string())),
            cst::Expression::Static(_) => Some((Receiver::Static, self.owner?.to_string())),
            cst::Expression::Parent(_) if self.owner.is_some() => Some((Receiver::Parent, "parent".into())),
            _ => None,
        }
    }

    fn function_call(&self, function: &cst::Expression, list: Option<Arguments>, found: &mut Found) {
        let value = assigned(function, found);
        let target = match value {
            cst::Expression::PartialApplication(call) if call.is_first_class_callable() => match call {
                cst::PartialApplication::Function(item) => item.function,
                cst::PartialApplication::Method(item) => return self.method_call(item.object, &item.method, list, found),
                cst::PartialApplication::StaticMethod(item) => {
                    if let (Some((receiver, _)), cst::ClassLikeMemberSelector::Identifier(method)) = (self.class_receiver(item.class), &item.method) {
                        self.static_call(receiver, MethodName::Known(text(method.value)), value, list, found);
                    }
                    return;
                }
            },
            cst::Expression::Array(_) | cst::Expression::LegacyArray(_) => {
                if let Some([cst::ArrayElement::Value(object), cst::ArrayElement::Value(method)]) = value.get_array_like_elements() {
                    let method = self.string(assigned(method.value, found)).unwrap_or_else(|| "*".into());
                    if let Some(class) = self.string(object.value) {
                        self.static_call(Receiver::Class(class), MethodName::Known(method), function, list, found);
                    } else if let Some(receiver) = self.receiver(object.value, found) {
                        found.calls.push(Call::Method { given: Supplied::from_list(list), receiver, name: MethodName::Known(method) });
                    }
                }
                return;
            }
            _ => value,
        };
        let (name, fallback, site) = if let cst::Expression::Identifier(identifier) = target {
            let name = self.class_name(identifier).to_ascii_lowercase();
            let is_local = matches!(identifier, cst::Identifier::Local(_)) && !self.names.is_imported(identifier);
            let fallback = name.rsplit_once('\\').filter(|_| is_local).map(|(_, short)| short.to_string());
            (name, fallback, target)
        } else if let Some(serde_json::Value::Array(items)) = self.constant(target) {
            if let [serde_json::Value::String(class), serde_json::Value::String(method)] = items.as_slice() {
                self.static_call(Receiver::Class(class.clone()), MethodName::Known(method.clone()), function, list, found);
            }
            return;
        } else if let Some(name) = self.string(target) {
            let name = name.trim_start_matches('\\');
            if let Some((class, method)) = name.split_once("::") {
                return self.static_call(Receiver::Class(class.into()), MethodName::Known(method.into()), function, list, found);
            }
            (name.to_ascii_lowercase(), None, function)
        } else {
            if let Some(receiver) = self.receiver(function, found) {
                found.calls.push(Call::Method { given: Supplied::from_list(list), receiver, name: MethodName::Known("__invoke".into()) });
            }
            return;
        };
        let place = self.place(site);
        let builtin = fallback.as_deref().unwrap_or(&name);
        let reason = function_reason(self, found, builtin, list);
        let parameter: &[u8] = match builtin {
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
            _ => b"",
        };
        let start = found.hits.len();
        if !parameter.is_empty()
            && let Some(value) = argument(list, 0, parameter)
        {
            self.write(value, found);
        }
        let callback = match builtin {
            "call_user_func" | "call_user_func_array" | "array_map" => argument(list, 0, b"callback"),
            "array_filter" | "array_walk" | "array_walk_recursive" | "array_reduce" | "usort" | "uasort" | "uksort" | "iterator_apply" => {
                argument(list, 1, b"callback")
            }
            _ => None,
        };
        let before = found.calls.len();
        if builtin == "strval"
            && let Some(value) = argument(list, 0, b"value")
        {
            self.as_string(value, found);
        }
        if let Some(value) = callback {
            let forwarded = match (builtin, list) {
                ("call_user_func", Some(Arguments::List([_, rest @ ..]))) => Some(Arguments::List(rest)),
                ("call_user_func", Some(Arguments::Array([_, rest @ ..]))) => Some(Arguments::Array(rest)),
                ("call_user_func_array", _) => argument(list, 1, b"args").and_then(|args| args.get_array_like_elements()).map(Arguments::Array),
                _ => None,
            };
            self.function_call(value, forwarded, found)
        }
        let callbacks = found.calls.split_off(before);
        found.calls.push(Call::Function { given: Supplied::from_list(list), name, fallback, callbacks, writes: found.hits.split_off(start), reason, place });
    }

    fn static_call(&self, receiver: Receiver, method: MethodName, site: &impl HasSpan, list: Option<Arguments>, found: &mut Found) {
        if let (Receiver::Class(class), MethodName::Known(method)) = (&receiver, &method)
            && !class.eq_ignore_ascii_case(WORKFLOW)
            && let Some(reason) = static_reason(self, found, class, method, list)
        {
            let hit = Hit { construct: format!("{class}::{method}()"), reason, place: self.place(site) };
            found.calls.push(Call::External { class: class.clone(), hit });
        }
        if let (Receiver::Class(class), MethodName::Known(method)) = (&receiver, &method)
            && class.eq_ignore_ascii_case(WORKFLOW)
        {
            found.calls.extend(unbound_handler::callbacks(self, method, list, found).into_iter().map(Call::Handler));
        }
        found.calls.push(Call::Method { given: Supplied::from_list(list), receiver, name: method });
    }

    fn as_string(&self, value: &cst::Expression, found: &mut Found) {
        if let Some(receiver) = self.receiver(value, found) {
            found.calls.push(Call::Method { given: Supplied::default(), receiver, name: MethodName::Known("__toString".into()) });
        }
    }

    fn default_randomizer(&self, value: &cst::Expression) -> bool {
        matches!(value.unparenthesized(), cst::Expression::Instantiation(item)
            if self.class_receiver(item.class).is_some_and(|(_,class)| class.eq_ignore_ascii_case("Random\\Randomizer"))
                && matches!(argument(item.argument_list.as_ref().map(|list| Arguments::List(list.arguments.as_slice())),0,b"engine"), None | Some(cst::Expression::Literal(cst::Literal::Null(_)))))
    }

    fn inputs(&self, value: &cst::Expression, found: &Found, seen: &mut HashSet<String>) -> Vec<Call> {
        match value.unparenthesized() {
            cst::Expression::Variable(cst::Variable::Direct(var)) => {
                let name = text(var.name);
                if let Some(value) = found.values.get(&name)
                    && seen.insert(name)
                {
                    return self.inputs(value, found, seen);
                }
                vec![]
            }
            cst::Expression::UnaryPrefix(unary) => self.inputs(unary.operand, found, seen),
            cst::Expression::Binary(binary) => {
                let mut inputs = self.inputs(binary.lhs, found, seen);
                inputs.extend(self.inputs(binary.rhs, found, seen));
                inputs
            }
            cst::Expression::Conditional(item) => {
                let mut inputs = self.inputs(item.condition, found, seen);
                for value in item.then.into_iter().chain([item.r#else]) {
                    inputs.extend(self.inputs(value, found, seen));
                }
                inputs
            }
            cst::Expression::Match(item) => {
                let mut inputs = self.inputs(item.expression, found, seen);
                for arm in item.arms.iter() {
                    if let cst::MatchArm::Expression(arm) = arm {
                        inputs.extend(arm.conditions.iter().flat_map(|condition| self.inputs(condition, found, seen)));
                    }
                    inputs.extend(self.inputs(arm.expression(), found, seen));
                }
                inputs
            }
            array @ (cst::Expression::Array(_) | cst::Expression::LegacyArray(_)) => {
                let mut inputs = vec![];
                for element in array.get_array_like_elements().unwrap_or_default() {
                    if let cst::ArrayElement::KeyValue(cst::KeyValueArrayElement { value, .. })
                    | cst::ArrayElement::Value(cst::ValueArrayElement { value, .. }) = element
                    {
                        inputs.extend(self.inputs(value, found, seen));
                    }
                }
                inputs
            }
            cst::Expression::Call(cst::Call::Function(call)) if is_described_call(call) => {
                call.argument_list.arguments.iter().flat_map(|argument| self.inputs(argument.value(), found, seen)).collect()
            }
            cst::Expression::Call(call) => {
                let mut source = Found { values: found.values.clone(), ..Found::default() };
                match call {
                    cst::Call::StaticMethod(call) => self.walk_in_static_method_call(call, &mut source),
                    cst::Call::Method(call) => self.walk_in_method_call(call, &mut source),
                    cst::Call::NullSafeMethod(call) => self.walk_in_null_safe_method_call(call, &mut source),
                    cst::Call::Function(call) => self.walk_in_function_call(call, &mut source),
                }
                source.calls
            }
            _ => vec![],
        }
    }

    fn replayed(&self, value: &cst::Expression, found: &mut Found) {
        let sources = self.inputs(value, found, &mut HashSet::new());
        if !sources.is_empty() {
            found.calls.push(Call::Replayed(sources, self.replay_hit(value)));
        }
    }

    fn replayed_arguments(&self, list: &cst::ArgumentList, found: &mut Found) {
        for argument in list.arguments.iter() {
            self.replayed(argument.value(), found);
        }
    }

    fn replay_hit(&self, value: &cst::Expression) -> Hit {
        Hit { construct: "Workflow::isReplaying()".into(), reason: REPLAY, place: self.place(value) }
    }

    fn is_logger(&self, value: &cst::Expression, found: &Found) -> bool {
        matches!(assigned(value, found), cst::Expression::Call(cst::Call::StaticMethod(call))
            if self.class_receiver(call.class).is_some_and(|(_, class)| class.eq_ignore_ascii_case(WORKFLOW))
                && matches!(self.method_name(&call.method, found), MethodName::Known(name) if name.eq_ignore_ascii_case("getLogger")))
    }

    fn guard<'arena>(&self, condition: &'arena cst::Expression<'arena>, found: &mut Found<'arena>, result: bool, walk: impl FnOnce(&mut Found<'arena>)) {
        let test = self.inputs(condition, found, &mut HashSet::new());
        self.walk_expression(condition, found);
        let start = found.calls.len();
        walk(found);
        if !test.is_empty() && (result || found.calls.len() > start) {
            let mut branches = found.calls.split_off(start);
            if result {
                branches.push(Call::Effect)
            }
            found.calls.push(Call::Guard { test, branches, hit: self.replay_hit(condition) });
        }
    }

    fn stub(&self, value: &cst::Expression, found: &Found) -> Option<bool> {
        let cst::Expression::Call(cst::Call::StaticMethod(call)) = assigned(value, found) else { return None };
        let maker = self.workflow_method(call, found)?;

        if AWAITED_STUBS.contains(&maker.as_str()) { Some(true) } else { STUBS.contains(&maker.as_str()).then_some(false) }
    }

    fn workflow_method(&self, call: &cst::StaticMethodCall, found: &Found) -> Option<String> {
        self.class_receiver(call.class).filter(|(_, class)| class.eq_ignore_ascii_case(WORKFLOW))?;
        match self.method_name(&call.method, found) {
            MethodName::Known(name) => Some(name.to_ascii_lowercase()),
            MethodName::Late(_) => None,
        }
    }

    fn promise(&self, value: &cst::Expression, found: &Found) -> Option<Call> {
        let value = value.unparenthesized();
        let (stub, callee) = match value {
            cst::Expression::Call(cst::Call::StaticMethod(call)) if self.workflow_method(call, found).is_some_and(|name| PROMISES.contains(&name.as_str())) => {
                (None, format!("{}::{}", self.source(call.class), self.source(&call.method)))
            }
            cst::Expression::Call(cst::Call::Method(call)) => {
                let stub = match (self.stub(call.object, found), self.receiver(call.object, found)) {
                    (Some(true), _) => None,
                    (None, Some(Receiver::Property(name))) => Some(name),
                    _ => return None,
                };
                (stub, format!("{}->{}", self.source(call.object), self.source(&call.method)))
            }
            _ => return None,
        };

        Some(Call::Promise { stub, hit: Hit { construct: format!("{callee}()"), reason: DROPPED, place: self.place(value) } })
    }

    fn promises(&self, value: &cst::Expression, found: &Found) -> Vec<Call> {
        match value.unparenthesized().get_array_like_elements() {
            Some(items) => items
                .iter()
                .filter_map(|item| match item {
                    cst::ArrayElement::Value(item) => self.promise(item.value, found),
                    cst::ArrayElement::KeyValue(item) => self.promise(item.value, found),
                    _ => None,
                })
                .collect(),
            None => self.promise(value, found).into_iter().collect(),
        }
    }

    fn report_unread(&self, parameters: &cst::FunctionLikeParameterList, block: &cst::Block, found: &mut Found) {
        let mut read = HashSet::new();
        Reads.walk_function_like_parameter_list(parameters, &mut read);
        Reads.walk_block(block, &mut read);
        for (variable, promise) in found.promises.drain(..) {
            if !read.contains(&variable) && !read.contains(EACH_VARIABLE) {
                found.calls.push(promise);
            }
        }
    }

    fn method_name(&self, method: &cst::ClassLikeMemberSelector, found: &Found) -> MethodName {
        let value = match method {
            cst::ClassLikeMemberSelector::Identifier(name) => return MethodName::Known(text(name.value)),
            cst::ClassLikeMemberSelector::Variable(cst::Variable::Direct(var)) => found.values.get(&text(var.name)).copied(),
            cst::ClassLikeMemberSelector::Expression(item) => Some(assigned(item.expression, found)),
            _ => None,
        };
        if let Some(cst::Expression::Access(cst::Access::ClassConstant(access))) = value
            && matches!(access.class, cst::Expression::Static(_))
            && let cst::ClassLikeConstantSelector::Identifier(name) = &access.constant
        {
            let at = At { file: self.path.into(), line: self.line(access), span: 0..0 };
            let node = Node::ClassConstant { class: "static".into(), name: text(name.value) };
            return MethodName::Late(Expr { at, node });
        }
        MethodName::Known(value.and_then(|value| self.string(value)).unwrap_or_else(|| "*".into()))
    }

    fn method_call(&self, object: &cst::Expression, method: &cst::ClassLikeMemberSelector, list: Option<Arguments>, found: &mut Found) {
        if let cst::ClassLikeMemberSelector::Identifier(name) = method
            && self.default_randomizer(assigned(object, found))
            && matches!(
                text(name.value).to_ascii_lowercase().as_str(),
                "getint" | "getbytes" | "getbytesfromstring" | "getfloat" | "nextfloat" | "nextint" | "pickarraykeys" | "shufflearray" | "shufflebytes"
            )
        {
            self.hit(object, format!("Random\\Randomizer::{}()", text(name.value)), RANDOM, found);
        }
        if self.stub(object, found).is_some() {
            found.calls.push(Call::Effect)
        }
        if let Some(receiver) = self.receiver(object, found) {
            let name = self.method_name(method, found);
            let mut given = Supplied::from_list(list);
            given.case = self.case_name(assigned(object, found));
            found.calls.push(Call::Method { given, receiver, name });
        }
    }

    fn hit(&self, node: &impl HasSpan, construct: String, reason: &'static str, found: &mut Found) {
        found.hits.push(Hit { construct, reason, place: self.place(node) });
    }

    fn write_elements(&self, elements: &cst::TokenSeparatedSequence<cst::ArrayElement>, found: &mut Found) {
        for element in elements.iter() {
            match element {
                cst::ArrayElement::KeyValue(item) => self.write(item.value, found),
                cst::ArrayElement::Value(item) => self.write(item.value, found),
                _ => {}
            }
        }
    }

    fn write(&self, target: &cst::Expression, found: &mut Found) {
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
}

struct Reads;

impl Reads {
    fn written(&self, target: &cst::Expression, read: &mut HashSet<String>) {
        match target {
            cst::Expression::Variable(cst::Variable::Direct(_)) => {}
            cst::Expression::ArrayAppend(append) => self.written(append.array, read),
            cst::Expression::ArrayAccess(access) => {
                self.written(access.array, read);
                self.walk_expression(access.index, read);
            }
            target => self.walk_expression(target, read),
        }
    }
}

impl<'ast, 'arena> Walker<'ast, 'arena, HashSet<String>> for Reads {
    fn walk_assignment(&self, assignment: &'ast cst::Assignment<'arena>, read: &mut HashSet<String>) {
        match assignment.operator {
            cst::AssignmentOperator::Assign(_) => self.written(assignment.lhs, read),
            _ => self.walk_expression(assignment.lhs, read),
        }
        self.walk_expression(assignment.rhs, read);
    }

    fn walk_in_direct_variable(&self, variable: &'ast cst::DirectVariable<'arena>, read: &mut HashSet<String>) {
        read.insert(text(variable.name));
    }

    fn walk_in_indirect_variable(&self, _variable: &'ast cst::IndirectVariable<'arena>, read: &mut HashSet<String>) {
        read.insert(EACH_VARIABLE.into());
    }

    fn walk_in_nested_variable(&self, _variable: &'ast cst::NestedVariable<'arena>, read: &mut HashSet<String>) {
        read.insert(EACH_VARIABLE.into());
    }

    fn walk_in_function_call(&self, call: &'ast cst::FunctionCall<'arena>, read: &mut HashSet<String>) {
        if let cst::Expression::Identifier(name) = call.function
            && VARIABLE_READERS.contains(&text(name.value()).to_ascii_lowercase().as_str())
        {
            read.insert(EACH_VARIABLE.into());
        }
    }
}

fn list_variable(target: &cst::Expression) -> Option<String> {
    match target {
        cst::Expression::Variable(cst::Variable::Direct(variable)) => Some(text(variable.name)),
        cst::Expression::ArrayAppend(append) => list_variable(append.array),
        cst::Expression::ArrayAccess(access) => list_variable(access.array),
        _ => None,
    }
}

fn switch_equal(left: &serde_json::Value, right: &serde_json::Value) -> bool {
    use serde_json::Value;
    fn truth(value: &Value) -> bool {
        match value {
            Value::Null => false,
            Value::Bool(value) => *value,
            Value::String(text) => !text.is_empty() && text != "0",
            _ => value.as_f64() != Some(0.0),
        }
    }
    fn number(value: &Value) -> Option<f64> {
        value.as_f64().or_else(|| value.as_str()?.trim().parse().ok())
    }
    match (left, right) {
        (Value::Bool(_), _) | (_, Value::Bool(_)) => truth(left) == truth(right),
        (Value::String(text), Value::Null) | (Value::Null, Value::String(text)) => text.is_empty(),
        (Value::Null, _) | (_, Value::Null) => truth(left) == truth(right),
        (Value::Number(a), Value::Number(b)) if a.is_i64() && b.is_i64() => a == b,
        _ => left == right || number(left).zip(number(right)).is_some_and(|(a, b)| a == b),
    }
}

fn is_choice(value: &cst::Expression) -> bool {
    match value.unparenthesized() {
        cst::Expression::Conditional(_) | cst::Expression::Match(_) => true,
        cst::Expression::Binary(binary) => {
            matches!(binary.operator, cst::BinaryOperator::And(_) | cst::BinaryOperator::Or(_) | cst::BinaryOperator::LowAnd(_) | cst::BinaryOperator::LowOr(_))
        }
        _ => false,
    }
}

fn is_described_call(call: &cst::FunctionCall) -> bool {
    matches!(call.function, cst::Expression::Identifier(identifier) if is_built_in_function(&text(identifier.last_segment()).to_ascii_lowercase()))
}

fn is_side_effect(scan: &Scan, call: &cst::StaticMethodCall) -> bool {
    let class = match call.class {
        cst::Expression::Identifier(identifier) => scan.class_name(identifier),
        _ => return false,
    };

    class.eq_ignore_ascii_case(WORKFLOW)
        && matches!(&call.method, cst::ClassLikeMemberSelector::Identifier(name) if name.value.eq_ignore_ascii_case(b"sideEffect"))
}

impl<'ast, 'arena> Walker<'ast, 'arena, Parsed> for Scan<'_> {
    fn walk_class(&self, class: &'ast cst::Class<'arena>, parsed: &mut Parsed) {
        let parent = class.extends.iter().flat_map(|extends| extends.types.iter()).next().map(|name| self.class_name(name));
        let interfaces = class.implements.iter().flat_map(|implements| implements.types.iter()).map(|name| self.class_name(name)).collect();
        self.unit(&class.name, parent, interfaces, &class.members, parsed);
    }

    fn walk_interface(&self, interface: &'ast cst::Interface<'arena>, parsed: &mut Parsed) {
        let interfaces = interface.extends.iter().flat_map(|extends| extends.types.iter()).map(|name| self.class_name(name)).collect();
        self.unit(&interface.name, None, interfaces, &interface.members, parsed);
    }

    fn walk_trait(&self, item: &'ast cst::Trait<'arena>, parsed: &mut Parsed) {
        self.unit(&item.name, None, vec![], &item.members, parsed);
    }

    fn walk_enum(&self, item: &'ast cst::Enum<'arena>, parsed: &mut Parsed) {
        let interfaces = item.implements.iter().flat_map(|implements| implements.types.iter()).map(|name| self.class_name(name)).collect();
        self.unit(&item.name, None, interfaces, &item.members, parsed);
    }

    fn walk_function(&self, function: &'ast cst::Function<'arena>, parsed: &mut Parsed) {
        let name = text(self.names.get(&function.name));
        let mut found = Found::default();
        self.walk_block(&function.body, &mut found);
        self.report_unread(&function.parameter_list, &function.body, &mut found);
        let mut body = self.body(&name, vec![], found, false);
        body.defaults = self.defaults(&function.parameter_list);
        parsed.functions.push(body);
    }
}

impl<'ast, 'arena> Walker<'ast, 'arena, Found<'arena>> for Scan<'_> {
    fn walk_block(&self, block: &'ast cst::Block<'arena>, found: &mut Found<'arena>) {
        for statement in block.statements.iter() {
            self.walk_statement(statement, found);
            if matches!(statement, cst::Statement::Return(_))
                || matches!(statement,cst::Statement::Expression(item) if matches!(item.expression.unparenthesized(),cst::Expression::Throw(_)))
            {
                break;
            }
        }
    }

    fn walk_in_statement_expression(&self, statement: &'ast cst::ExpressionStatement<'arena>, found: &mut Found<'arena>) {
        if let cst::Expression::Assignment(assignment) = statement.expression.unparenthesized() {
            if matches!(assignment.operator, cst::AssignmentOperator::Assign(_))
                && let Some(variable) = list_variable(assignment.lhs)
            {
                let promises = self.promises(assignment.rhs, found);
                found.promises.extend(promises.into_iter().map(|promise| (variable.clone(), promise)));
            }
        } else if let Some(promise) = self.promise(statement.expression, found) {
            found.calls.push(promise);
        }
    }

    fn walk_if(&self, item: &'ast cst::If<'arena>, found: &mut Found<'arena>) {
        if !item.condition.unparenthesized().is_false() {
            return self.guard(item.condition, found, false, |found| self.walk_if_body(&item.body, found));
        }
        match &item.body {
            cst::IfBody::Statement(body) => {
                for clause in body.else_if_clauses.iter() {
                    self.walk_if_statement_body_else_if_clause(clause, found);
                }
                if let Some(clause) = &body.else_clause {
                    self.walk_if_statement_body_else_clause(clause, found);
                }
            }
            cst::IfBody::ColonDelimited(body) => {
                for clause in body.else_if_clauses.iter() {
                    self.walk_if_colon_delimited_body_else_if_clause(clause, found);
                }
                if let Some(clause) = &body.else_clause {
                    self.walk_if_colon_delimited_body_else_clause(clause, found);
                }
            }
        }
    }

    fn walk_if_statement_body_else_if_clause(&self, item: &'ast cst::IfStatementBodyElseIfClause<'arena>, found: &mut Found<'arena>) {
        self.guard(item.condition, found, false, |found| self.walk_statement(item.statement, found));
    }

    fn walk_conditional(&self, item: &'ast cst::Conditional<'arena>, found: &mut Found<'arena>) {
        self.guard(item.condition, found, found.result == Some(item.span().start.offset), |found| {
            if let Some(then) = item.then {
                self.walk_expression(then, found);
            }
            self.walk_expression(item.r#else, found);
        });
    }

    fn walk_binary(&self, item: &'ast cst::Binary<'arena>, found: &mut Found<'arena>) {
        if matches!(item.operator, cst::BinaryOperator::And(_) | cst::BinaryOperator::Or(_) | cst::BinaryOperator::LowAnd(_) | cst::BinaryOperator::LowOr(_)) {
            self.guard(item.lhs, found, found.result == Some(item.span().start.offset), |found| self.walk_expression(item.rhs, found));
        } else {
            walker::walk_binary(self, item, found);
        }
    }

    fn walk_match(&self, item: &'ast cst::Match<'arena>, found: &mut Found<'arena>) {
        if matches!(self.receiver(item.expression, found), Some(Receiver::This)) {
            let mut all = vec![];
            let mut branches = vec![];
            let mut default = None;
            for arm in item.arms.iter() {
                match arm {
                    cst::MatchArm::Expression(arm) => {
                        let Some(cases) = arm.conditions.iter().map(|condition| self.case_name(condition)).collect::<Option<Vec<_>>>() else {
                            return walker::walk_match(self, item, found);
                        };
                        all.extend(cases.iter().cloned());
                        branches.push((cases, false, arm.expression));
                    }
                    cst::MatchArm::Default(arm) => default = Some(arm.expression),
                }
            }
            if let Some(expression) = default {
                branches.push((all, true, expression));
            }
            for (cases, default, expression) in branches {
                let mut branch = Found { values: found.values.clone(), ..Found::default() };
                self.walk_expression(expression, &mut branch);
                found.calls.push(Call::Branch { condition: Condition::Cases(cases, default), hits: branch.hits, calls: branch.calls });
            }
            return;
        }
        let Some(subject) = self.scalar(assigned(item.expression, found)) else {
            return self.guard(item.expression, found, found.result == Some(item.span().start.offset), |found| {
                for arm in item.arms.iter() {
                    self.walk_match_arm(arm, found);
                }
            });
        };
        let mut default = None;
        for (index, arm) in item.arms.iter().enumerate() {
            match arm {
                cst::MatchArm::Default(arm) => default = Some(arm.expression),
                cst::MatchArm::Expression(arm) => {
                    for (position, condition) in arm.conditions.iter().enumerate() {
                        let Some(value) = self.scalar(assigned(condition, found)) else {
                            return self.guard(condition, found, found.result == Some(item.span().start.offset), |found| {
                                for next in arm.conditions.iter().skip(position + 1) {
                                    self.walk_expression(next, found);
                                }
                                self.walk_expression(arm.expression, found);
                                for next in item.arms.iter().skip(index + 1) {
                                    self.walk_match_arm(next, found);
                                }
                                if let Some(value) = default {
                                    self.walk_expression(value, found);
                                }
                            });
                        };
                        if value == subject {
                            return self.walk_expression(arm.expression, found);
                        }
                    }
                }
            }
        }
        if let Some(value) = default {
            self.walk_expression(value, found)
        }
    }

    fn walk_while(&self, item: &'ast cst::While<'arena>, found: &mut Found<'arena>) {
        self.replayed(item.condition, found);
        walker::walk_while(self, item, found);
    }

    fn walk_do_while(&self, item: &'ast cst::DoWhile<'arena>, found: &mut Found<'arena>) {
        walker::walk_do_while(self, item, found);
        self.replayed(item.condition, found);
    }

    fn walk_for(&self, item: &'ast cst::For<'arena>, found: &mut Found<'arena>) {
        for initialization in item.initializations.iter() {
            self.walk_expression(initialization, found);
        }
        for condition in item.conditions.iter() {
            self.replayed(condition, found);
            self.walk_expression(condition, found);
        }
        for increment in item.increments.iter() {
            self.walk_expression(increment, found);
        }
        self.walk_for_body(&item.body, found);
    }

    fn walk_switch(&self, item: &'ast cst::Switch<'arena>, found: &mut Found<'arena>) {
        self.replayed(item.expression, found);
        for case in item.body.cases() {
            if let Some(expression) = case.expression() {
                self.replayed(expression, found);
            }
        }
        let Some(subject) = self.scalar(assigned(item.expression, found)) else { return walker::walk_switch(self, item, found) };
        let cases = item.body.cases();
        let mut start = cases.len();
        for (i, case) in cases.iter().enumerate() {
            let Some(expression) = case.expression() else {
                start = i;
                continue;
            };
            let Some(value) = self.scalar(assigned(expression, found)) else { return walker::walk_switch(self, item, found) };
            if switch_equal(&subject, &value) {
                start = i;
                break;
            }
        }
        for case in &cases[start..] {
            for statement in case.statements() {
                self.walk_statement(statement, found);
                if matches!(statement, cst::Statement::Break(_) | cst::Statement::Return(_) | cst::Statement::Continue(_))
                    || matches!(statement,cst::Statement::Expression(item) if matches!(item.expression.unparenthesized(),cst::Expression::Throw(_)))
                {
                    return;
                }
            }
        }
    }

    fn walk_arrow_function(&self, arrow: &'ast cst::ArrowFunction<'arena>, found: &mut Found<'arena>) {
        let scan = Scan { parameters: Some(&arrow.parameter_list), is_callback: true, ..*self };
        let values = found.values.clone();
        for param in arrow.parameter_list.parameters.iter() {
            found.values.remove(&text(param.variable.name));
        }
        scan.replayed(arrow.expression, found);
        walker::walk_arrow_function(&scan, arrow, found);
        found.values = values;
    }

    fn walk_closure(&self, closure: &'ast cst::Closure<'arena>, found: &mut Found<'arena>) {
        walker::walk_closure(&Scan { is_callback: true, ..*self }, closure, found);
    }

    fn walk_function_call(&self, call: &'ast cst::FunctionCall<'arena>, found: &mut Found<'arena>) {
        if !is_described_call(call) {
            self.replayed_arguments(&call.argument_list, found);
        }
        walker::walk_function_call(self, call, found);
    }

    fn walk_method_call(&self, call: &'ast cst::MethodCall<'arena>, found: &mut Found<'arena>) {
        if !self.is_logger(call.object, found) {
            self.replayed_arguments(&call.argument_list, found);
        }
        walker::walk_method_call(self, call, found);
    }

    fn walk_null_safe_method_call(&self, call: &'ast cst::NullSafeMethodCall<'arena>, found: &mut Found<'arena>) {
        self.replayed_arguments(&call.argument_list, found);
        walker::walk_null_safe_method_call(self, call, found);
    }

    fn walk_instantiation(&self, item: &'ast cst::Instantiation<'arena>, found: &mut Found<'arena>) {
        if let Some(list) = &item.argument_list {
            self.replayed_arguments(list, found);
        }
        walker::walk_instantiation(self, item, found);
    }

    fn walk_anonymous_class(&self, class: &'ast cst::AnonymousClass<'arena>, found: &mut Found<'arena>) {
        if let Some(arguments) = &class.argument_list {
            self.walk_partial_argument_list(arguments, found);
        }
        let scan = Scan { owner: None, parameters: None, is_callback: false, ..*self };
        for member in class.members.iter() {
            scan.walk_class_like_member(member, found);
        }
    }

    fn walk_in_function_call(&self, call: &'ast cst::FunctionCall<'arena>, found: &mut Found<'arena>) {
        self.function_call(call.function, Some(Arguments::List(call.argument_list.arguments.as_slice())), found);
    }

    fn walk_in_throw(&self, _item: &'ast cst::Throw<'arena>, found: &mut Found<'arena>) {
        found.calls.push(Call::Effect);
    }

    fn walk_in_yield(&self, _item: &'ast cst::Yield<'arena>, found: &mut Found<'arena>) {
        found.calls.push(Call::Effect);
    }

    fn walk_return(&self, item: &'ast cst::Return<'arena>, found: &mut Found<'arena>) {
        let sources = item.value.map_or_else(Vec::new, |value| self.inputs(value, found, &mut HashSet::new()));
        let hit = item.value.filter(|value| !is_choice(value)).map(|value| self.replay_hit(value));
        found.calls.push(Call::Return(sources, hit));
        if let Some(value) = item.value.filter(|_| self.is_callback) {
            self.replayed(value, found);
        }
        if let Some(value) = item.value
            && matches!(value.unparenthesized(), cst::Expression::Closure(_) | cst::Expression::ArrowFunction(_))
        {
            let mut callback = Found { values: found.values.clone(), ..Found::default() };
            self.walk_expression(value, &mut callback);
            found.calls.push(Call::Branch { condition: Condition::ReturnedClosure, hits: callback.hits, calls: callback.calls });
        } else {
            let previous = found.result;
            found.result = item.value.map(|value| value.unparenthesized().span().start.offset);
            walker::walk_return(self, item, found);
            found.result = previous;
        }
    }

    fn walk_static_method_call(&self, call: &'ast cst::StaticMethodCall<'arena>, found: &mut Found<'arena>) {
        if !is_side_effect(self, call) {
            self.replayed_arguments(&call.argument_list, found);
            return walker::walk_static_method_call(self, call, found);
        }
        found.calls.push(Call::Effect);
        for argument in call.argument_list.arguments.iter() {
            let value = argument.value().unparenthesized();
            match value {
                cst::Expression::Variable(cst::Variable::Direct(var)) if found.callbacks.contains_key(&text(var.name)) => {}
                cst::Expression::Access(cst::Access::Property(access)) if matches!(self.receiver(access.object, found), Some(Receiver::This)) => {
                    if let cst::ClassLikeMemberSelector::Identifier(name) = &access.property {
                        found.calls.push(Call::Method {
                            given: Supplied::default(),
                            receiver: Receiver::This,
                            name: MethodName::Known(format!("${}", text(name.value))),
                        });
                    }
                }
                cst::Expression::Closure(closure) => self.walk_function_like_parameter_list(&closure.parameter_list, found),
                cst::Expression::ArrowFunction(arrow) => self.walk_function_like_parameter_list(&arrow.parameter_list, found),
                cst::Expression::Call(_) => {
                    let first = found.calls.len();
                    self.walk_expression(value, found);
                    if let Some(Call::Method { given, .. } | Call::Function { given, .. }) = found.calls.get_mut(first) {
                        given.side_effect = true;
                    }
                }
                _ => self.walk_expression(value, found),
            }
        }
    }

    fn walk_in_static_method_call(&self, call: &'ast cst::StaticMethodCall<'arena>, found: &mut Found<'arena>) {
        if let Some(receiver) = self.class_receiver(call.class).map(|pair| pair.0).or_else(|| self.receiver(call.class, found)) {
            self.static_call(receiver, self.method_name(&call.method, found), call, Some(Arguments::List(call.argument_list.arguments.as_slice())), found);
        }
    }

    fn walk_in_property_access(&self, access: &'ast cst::PropertyAccess<'arena>, found: &mut Found<'arena>) {
        if let (Some(receiver), cst::ClassLikeMemberSelector::Identifier(name)) = (self.receiver(access.object, found), &access.property) {
            found.calls.push(Call::Method {
                given: Supplied::default(),
                receiver: receiver.clone(),
                name: MethodName::Known(format!("${}", text(name.value))),
            });
            found.calls.push(Call::Method { given: Supplied::default(), receiver, name: MethodName::Known(format!("${}()", text(name.value))) });
        }
    }

    fn walk_in_method_call(&self, call: &'ast cst::MethodCall<'arena>, found: &mut Found<'arena>) {
        self.method_call(call.object, &call.method, Some(Arguments::List(call.argument_list.arguments.as_slice())), found);
    }

    fn walk_in_null_safe_method_call(&self, call: &'ast cst::NullSafeMethodCall<'arena>, found: &mut Found<'arena>) {
        self.method_call(call.object, &call.method, Some(Arguments::List(call.argument_list.arguments.as_slice())), found);
    }

    fn walk_in_instantiation(&self, item: &'ast cst::Instantiation<'arena>, found: &mut Found<'arena>) {
        let Some((receiver, class)) = self.constructed(item.class, found) else {
            return;
        };
        if let Some(reason) = instance_reason(self, found, &class, item.argument_list.as_ref().map(|list| Arguments::List(list.arguments.as_slice()))) {
            self.hit(item, format!("new {class}()"), reason, found);
        }
        found.calls.push(Call::Method {
            given: Supplied::from_list(item.argument_list.as_ref().map(|args| Arguments::List(args.arguments.as_slice()))),
            receiver,
            name: MethodName::Known(CONSTRUCTOR.into()),
        });
    }

    fn walk_in_unset(&self, statement: &'ast cst::Unset<'arena>, found: &mut Found<'arena>) {
        for value in statement.values.iter() {
            if let cst::Expression::Variable(cst::Variable::Direct(var)) = value {
                found.values.remove(&text(var.name));
                found.references.remove(&text(var.name));
            }
            self.write(value, found);
        }
    }

    fn walk_assignment(&self, assignment: &'ast cst::Assignment<'arena>, found: &mut Found<'arena>) {
        let is_simple =
            matches!((assignment.lhs, &assignment.operator), (cst::Expression::Variable(cst::Variable::Direct(_)), cst::AssignmentOperator::Assign(_)));
        let is_guarded = matches!(assignment.lhs, cst::Expression::Access(cst::Access::Property(_))) && is_choice(assignment.rhs);
        if !is_simple && !is_guarded {
            self.replayed(assignment.rhs, found);
        }
        if matches!(assignment.operator, cst::AssignmentOperator::Concat(_)) {
            self.as_string(assignment.rhs, found);
        }
        if let cst::Expression::Access(cst::Access::Property(access)) = assignment.lhs
            && matches!(access.property, cst::ClassLikeMemberSelector::Identifier(_))
            && matches!(assignment.operator, cst::AssignmentOperator::Assign(_))
        {
            found.calls.push(Call::Effect);
            if let Some(is_awaited) = self.stub(assignment.rhs, found)
                && let cst::ClassLikeMemberSelector::Identifier(name) = &access.property
            {
                found.stubs.insert(text(name.value), is_awaited);
            }
            self.walk_expression(access.object, found);
            if matches!(assignment.rhs.unparenthesized(), cst::Expression::Closure(_) | cst::Expression::ArrowFunction(_))
                && matches!(self.receiver(access.object, found), Some(Receiver::This))
                && let cst::ClassLikeMemberSelector::Identifier(property) = &access.property
            {
                let mut callback = Found { values: found.values.clone(), ..Found::default() };
                self.walk_expression(assignment.rhs, &mut callback);
                found.stored.push((format!("${}()", text(property.value)), callback));
            } else {
                let previous = found.result.replace(assignment.rhs.unparenthesized().span().start.offset);
                self.walk_expression(assignment.rhs, found);
                found.result = previous;
            }
            return;
        }
        if let cst::Expression::Variable(cst::Variable::Direct(var)) = assignment.lhs
            && matches!(assignment.rhs.unparenthesized(), cst::Expression::Closure(_) | cst::Expression::ArrowFunction(_))
        {
            self.walk_in_assignment(assignment, found);
            if let cst::Expression::Closure(closure) = assignment.rhs.unparenthesized()
                && closure.use_clause.as_ref().is_some_and(|clause| clause.variables.iter().any(|item| item.ampersand.is_some()))
            {
                found.callbacks.insert(text(var.name), Callback::ByReference(assignment.rhs));
                return;
            }
            let hits = found.hits.len();
            let calls = found.calls.len();
            self.walk_expression(assignment.rhs, found);
            found.callbacks.insert(text(var.name), Callback::Bound(found.hits.split_off(hits), found.calls.split_off(calls)));
        } else {
            walker::walk_assignment(self, assignment, found);
        }
    }

    fn walk_in_assignment(&self, assignment: &'ast cst::Assignment<'arena>, found: &mut Found<'arena>) {
        if let cst::Expression::Variable(cst::Variable::Direct(var)) = assignment.lhs {
            let name = text(var.name);
            if matches!(assignment.operator, cst::AssignmentOperator::Assign(_)) {
                found.callbacks.remove(&name);
                found.values.insert(name.clone(), assignment.rhs.unparenthesized());
            } else {
                found.values.remove(&name);
            }
            if let cst::Expression::UnaryPrefix(unary) = assignment.rhs
                && matches!(unary.operator, cst::UnaryPrefixOperator::Reference(_))
            {
                found.references.remove(&name);
                if let cst::Expression::Access(cst::Access::StaticProperty(property)) = unary.operand {
                    found.references.insert(name, self.source(property));
                }
                return;
            }
        }
        self.write(assignment.lhs, found);
    }

    fn walk_in_binary(&self, binary: &'ast cst::Binary<'arena>, found: &mut Found<'arena>) {
        if binary.operator.is_concatenation() {
            self.as_string(binary.lhs, found);
            self.as_string(binary.rhs, found);
        }
    }

    fn walk_in_string_part(&self, part: &'ast cst::StringPart<'arena>, found: &mut Found<'arena>) {
        match part {
            cst::StringPart::Expression(value) => self.as_string(value, found),
            cst::StringPart::BracedExpression(value) => self.as_string(value.expression, found),
            _ => {}
        }
    }

    fn walk_in_unary_prefix(&self, unary: &'ast cst::UnaryPrefix<'arena>, found: &mut Found<'arena>) {
        if matches!(unary.operator, cst::UnaryPrefixOperator::StringCast(..)) {
            self.as_string(unary.operand, found);
        }
        if matches!(unary.operator, cst::UnaryPrefixOperator::PreIncrement(_) | cst::UnaryPrefixOperator::PreDecrement(_)) {
            self.write(unary.operand, found);
        }
    }

    fn walk_in_unary_postfix(&self, unary: &'ast cst::UnaryPostfix<'arena>, found: &mut Found<'arena>) {
        self.write(unary.operand, found);
    }

    fn walk_in_static(&self, statement: &'ast cst::Static<'arena>, found: &mut Found<'arena>) {
        for item in statement.items.iter() {
            let variable = match item {
                cst::StaticItem::Abstract(item) => &item.variable,
                cst::StaticItem::Concrete(item) => &item.variable,
            };
            self.hit(statement, format!("static {}", String::from_utf8_lossy(variable.name)), SHARED_STATE, found);
        }
    }

    fn walk_in_global(&self, statement: &'ast cst::Global<'arena>, found: &mut Found<'arena>) {
        for variable in statement.variables.iter() {
            self.hit(statement, format!("global {}", self.source(variable)), SHARED_STATE, found);
        }
    }

    fn walk_in_direct_variable(&self, variable: &'ast cst::DirectVariable<'arena>, found: &mut Found<'arena>) {
        let name = text(variable.name);
        if let Some(callback) = found.callbacks.remove(&name) {
            match &callback {
                Callback::Bound(hits, calls) => {
                    found.hits.extend_from_slice(hits);
                    found.calls.extend_from_slice(calls);
                }
                Callback::ByReference(value) => self.walk_expression(value, found),
            }
            found.callbacks.insert(name, callback);
        }
        if let Some(reason) = variable_reason(variable.name) {
            self.hit(variable, String::from_utf8_lossy(variable.name).into_owned(), reason, found);
        }
    }

    fn walk_in_echo(&self, echo: &'ast cst::Echo<'arena>, found: &mut Found<'arena>) {
        for value in echo.values.iter() {
            self.as_string(value, found);
        }
        self.hit(echo, "echo".into(), OUTPUT, found);
    }

    fn walk_in_echo_tag(&self, echo: &'ast cst::EchoTag<'arena>, found: &mut Found<'arena>) {
        for value in echo.values.iter() {
            self.as_string(value, found);
        }
        self.hit(echo, "echo".into(), OUTPUT, found);
    }

    fn walk_in_exit_construct(&self, exit: &'ast cst::ExitConstruct<'arena>, found: &mut Found<'arena>) {
        self.hit(exit, "exit".into(), process_end::REASON, found);
    }

    fn walk_in_die_construct(&self, die: &'ast cst::DieConstruct<'arena>, found: &mut Found<'arena>) {
        self.hit(die, "die".into(), process_end::REASON, found);
    }

    fn walk_in_print_construct(&self, print: &'ast cst::PrintConstruct<'arena>, found: &mut Found<'arena>) {
        self.as_string(print.value, found);
        self.hit(print, "print".into(), OUTPUT, found);
    }

    fn walk_in_shell_execute_string(&self, string: &'ast cst::ShellExecuteString<'arena>, found: &mut Found<'arena>) {
        self.hit(string, "backtick operator".into(), PROCESS, found);
    }
}
