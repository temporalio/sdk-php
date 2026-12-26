use super::callees::Callee;
use super::filled::Filled;
use super::functions::Functions;
use super::site::Site;
use super::static_access::{Access, State};
use super::written::Written;
use foldhash::HashMap;
use mago_codex::metadata::CodebaseMetadata;

pub fn reads_of_static_state(
    codebase: &CodebaseMetadata,
    functions: &mut Functions,
    accesses: &[Access],
) -> Vec<Site> {
    let mut changeable = HashMap::default();
    for access in accesses.iter().filter(|access| access.is_written) {
        let function = || functions.add_static_state(&name_of(codebase, access.state));
        changeable.entry(access.state).or_insert_with(function);
    }
    let reads = accesses.iter().filter(|access| access.is_read);
    let sites = reads.filter_map(|access| {
        let function = changeable.get(&access.state)?;
        Some(Site {
            caller: access.caller,
            name: name_of(codebase, access.state),
            line: access.line,
            range: (0, 0),
            target: Callee::ForAnyClass(*function).into(),
            arguments: vec![],
            written: Written::default(),
            filled: Filled::default(),
        })
    });
    sites.collect()
}

fn name_of(codebase: &CodebaseMetadata, state: State) -> String {
    match state {
        State::Variable { name, .. } => name.to_string(),
        State::Property { class, name } => {
            let class = &codebase.class_likes[&class].original_name;
            format!("{class}::{name}")
        }
    }
}
