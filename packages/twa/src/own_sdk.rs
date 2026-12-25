use std::path::{Path, PathBuf};

const SDK: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/sdk.rs"));
const REQUIRED_PACKAGES: &str = include_str!("required_packages.php");
const PACKAGES: [(&str, &str); 3] = [
    ("Temporal\\", "Temporal\\Workflow\\WorkflowInterface"),
    ("React\\Promise\\", "React\\Promise\\PromiseInterface"),
    ("Psr\\Log\\", "Psr\\Log\\LoggerInterface"),
];

pub struct Source {
    pub path: PathBuf,
    pub text: &'static str,
}

pub fn own_source(class: &str, is_installed: impl Fn(&str) -> bool) -> Option<Source> {
    let (prefix, _) = PACKAGES.iter().find(|(prefix, sign)| class.starts_with(prefix) && !is_installed(sign))?;
    if *prefix != "Temporal\\" {
        return Some(Source { path: "vendor/required_packages.php".into(), text: REQUIRED_PACKAGES });
    }
    let position = SDK.binary_search_by_key(&class, |(name, _)| name).ok()?;
    let file = SDK[position].0.trim_start_matches(prefix).replace('\\', "/");

    Some(Source { path: Path::new("vendor/temporal/sdk/src").join(file + ".php"), text: SDK[position].1 })
}
