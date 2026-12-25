use super::body::Body;
use super::classes::Classes;
use super::codebase::scan;
use super::development::Development;
use super::functions::Name;
use super::native::calls_of_parameters;
use super::rows::link;
use super::site::Site;
use super::source::{Source, is_of_composer};
use crate::graph::{FunctionId, Graph};
use foldhash::HashMap;
use mago_allocator::LocalArena;
use mago_analyzer::Analyzer;
use mago_analyzer::analysis_result::AnalysisResult;
use mago_analyzer::error::AnalysisError;
use mago_analyzer::plugin::PluginRegistry;
use mago_analyzer::settings::Settings;
use mago_codex::reference::SymbolReferences;
use mago_database::file::File;
use mago_names::resolver::NameResolver;
use mago_syntax::cst::Node;
use mago_syntax::parser::parse_file;
use mago_word::{ascii_lowercase_word, empty_word};
use rayon::ThreadPoolBuilder;
use rayon::prelude::*;

const STACK_FOR_DEEP_SYNTAX: usize = 256 << 20;

pub struct Project {
    pub graph: Graph,
    pub own: Vec<FunctionId>,
    ids: HashMap<Name, FunctionId>,
}

impl Project {
    pub fn read(sources: Vec<Source>) -> Result<Self, AnalysisError> {
        let pool = ThreadPoolBuilder::new()
            .stack_size(STACK_FOR_DEEP_SYNTAX)
            .build();
        pool.expect("the system starts threads")
            .install(|| analyze(sources))
    }

    pub fn find(&self, name: &str) -> Option<FunctionId> {
        let (class, function) = name
            .trim_start_matches('\\')
            .rsplit_once("::")
            .unwrap_or(("", name));
        let class = if class.is_empty() {
            empty_word()
        } else {
            ascii_lowercase_word(class.as_bytes())
        };
        self.ids
            .get(&(
                class,
                ascii_lowercase_word(function.trim_start_matches('\\').as_bytes()),
            ))
            .copied()
    }
}

fn analyze(sources: Vec<Source>) -> Result<Project, AnalysisError> {
    let settings = Settings {
        analyze_dead_code: true,
        ..Settings::default()
    };
    let (composer, sources): (Vec<_>, Vec<_>) = sources
        .into_iter()
        .partition(|source| is_of_composer(&source.name));
    let files: Vec<File> = sources.into_par_iter().map(Source::into_file).collect();
    let development = Development::new(&composer, &files);
    let (codebase, functions) = scan(&files, &settings);
    let classes = Classes {
        codebase: &codebase,
        functions: &functions,
        development: &development,
        is_development: false,
    };
    let of_files = files
        .into_par_iter()
        .map(|file| sites_of_file(&file, classes.seen_from(file.id), &settings));
    let sites = of_files.collect::<Result<Vec<_>, _>>()?;
    let mut linked = link(classes, sites.into_iter().flatten().collect());
    linked
        .calls
        .extend(calls_of_parameters(&codebase, &functions));
    drop(codebase);
    let (graph, own, ids) = functions.into_graph(linked);
    Ok(Project { graph, own, ids })
}

fn sites_of_file(
    file: &File,
    classes: Classes,
    settings: &Settings,
) -> Result<Vec<Site>, AnalysisError> {
    let arena = LocalArena::new();
    let program = parse_file(&arena, file);
    let names = NameResolver::new(&arena).resolve(program);
    let plugins = PluginRegistry::with_library_providers();
    let analyzer = Analyzer::new(
        &arena,
        file,
        &names,
        classes.codebase,
        &plugins,
        settings.clone(),
    );
    let mut result = AnalysisResult::new(SymbolReferences::new());
    let artifacts = analyzer.analyze_with_artifacts(program, &mut result)?;
    let mut body = Body::new(classes, &names, &artifacts, file);
    body.walk(Node::Program(program));
    Ok(body.into_sites())
}
