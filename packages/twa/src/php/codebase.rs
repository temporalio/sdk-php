use super::functions::Functions;
use foldhash::HashSet;
use mago_allocator::LocalArena;
use mago_analyzer::settings::Settings;
use mago_codex::metadata::CodebaseMetadata;
use mago_codex::populator::populate_codebase_parallel;
use mago_codex::reference::SymbolReferences;
use mago_codex::scanner::scan_program;
use mago_database::file::File;
use mago_names::resolver::NameResolver;
use mago_prelude::Prelude;
use mago_syntax::parser::parse_file;
use mago_word::WordSet;
use rayon::prelude::*;

pub fn scan(
    files: &[File],
    settings: &Settings,
    is_closed: fn(&str) -> bool,
) -> (CodebaseMetadata, Functions) {
    let mut codebase = Prelude::build().metadata;
    let mut functions = Functions::native(&codebase);
    let parts: Vec<_> = files
        .par_iter()
        .map(|file| scan_file(file, settings))
        .collect();
    for (file, part) in files.iter().zip(&parts) {
        functions.add_file(file, part, is_closed);
    }
    codebase.extend_many_parallel(parts);
    let mut references = SymbolReferences::new();
    populate_codebase_parallel(
        &mut codebase,
        &mut references,
        WordSet::default(),
        HashSet::default(),
    );
    functions.bind(&codebase);
    (codebase, functions)
}

fn scan_file(file: &File, settings: &Settings) -> CodebaseMetadata {
    let arena = LocalArena::new();
    let program = parse_file(&arena, file);
    let names = NameResolver::new(&arena).resolve(program);
    scan_program(&arena, file, program, &names, settings.version)
}
