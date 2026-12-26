use crate::folder::{Folder, success};
use std::path::Path;
use twa::run::{run, run_model};

const MODULE: (&str, &str) = ("go.mod", "module example.com/news\n");
const WORKSPACE: (&str, &str) = ("go.work", "use ./news\n");
const PACKAGE: (&str, &str) = ("composer.json", "{}");

fn error_of(folder: &Folder) -> Option<String> {
    let answer = run(folder.path(), false);
    answer.err().map(|error| error.to_string())
}

#[test]
fn a_folder_with_a_go_module_is_a_go_project() {
    let error = Some("twa does not read Go projects yet".to_string());
    assert_eq!(error_of(&Folder::with(&[MODULE])), error);
    assert_eq!(error_of(&Folder::with(&[WORKSPACE])), error);
}

#[test]
fn a_folder_with_a_composer_file_is_a_php_project() {
    let folder = Folder::with(&[MODULE, WORKSPACE, PACKAGE]);
    assert_eq!(folder.check(), success("The project has no workflows.\n"));
}

#[test]
fn the_model_reads_only_php_projects() {
    let folder = Folder::with(&[MODULE]);
    let answer = run_model(folder.path(), Path::new(env!("CARGO_BIN_EXE_twa")));
    assert_eq!(
        answer.err().map(|error| error.to_string()),
        Some("twa model reads only PHP projects".to_string())
    );
}
