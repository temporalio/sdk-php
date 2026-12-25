use twa_php::index::Library;

pub const SDK_SIGN: &str = "Temporal\\Workflow\\WorkflowInterface";
const SDK: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/sdk.rs"));
const PROMISES: (&str, &str) = ("vendor/react/promise.php", include_str!("../../libraries/react_promise.php"));
const LOGGERS: (&str, &str) = ("vendor/psr/log.php", include_str!("../../libraries/psr_log.php"));

pub fn embedded() -> Vec<Library> {
    vec![
        Library { absent: SDK_SIGN, files: SDK.to_vec() },
        Library { absent: "React\\Promise\\PromiseInterface", files: vec![PROMISES] },
        Library { absent: "Psr\\Log\\LoggerInterface", files: vec![LOGGERS] },
    ]
}
