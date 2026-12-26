use super::body::{Body, Found};
use super::borders::Borders;
use super::classes::Classes;
use super::clean_calls::CleanCalls;
use super::codebase::scan;
use super::defaults::Defaults;
use super::development::Development;
use super::families::Families;
use super::functions::{Name, name_of};
use super::native::calls_of_parameters;
use super::rows::{Start, link};
use super::source::{Source, is_of_composer};
use super::static_state::reads_of_static_state;
use crate::flow::Tree;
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
use rayon::ThreadPoolBuilder;
use rayon::prelude::*;

const STACK_FOR_DEEP_SYNTAX: usize = 256 << 20;

pub struct Project {
    pub graph: Graph,
    pub own: Vec<FunctionId>,
    pub starts: Vec<Start>,
    pub(super) general: HashMap<FunctionId, FunctionId>,
    pub(super) ids: HashMap<Name, FunctionId>,
    pub static_state: Vec<FunctionId>,
    pub families: Families,
    pub(super) trees: HashMap<FunctionId, Tree>,
}

impl Project {
    pub fn read(sources: Vec<Source>, borders: Borders) -> Result<Self, AnalysisError> {
        let pool = ThreadPoolBuilder::new()
            .stack_size(STACK_FOR_DEEP_SYNTAX)
            .build();
        pool.expect("the system starts threads")
            .install(|| analyze(sources, borders))
    }

    pub fn is_own(&self, function: FunctionId) -> bool {
        self.own.binary_search(&self.general(function)).is_ok()
    }

    pub fn general(&self, function: FunctionId) -> FunctionId {
        *self.general.get(&function).unwrap_or(&function)
    }

    pub fn tree(&self, function: FunctionId) -> Option<&Tree> {
        let general = self.general.get(&function).unwrap_or(&function);
        self.trees.get(general)
    }

    pub fn rows_of(&self, function: FunctionId) -> Vec<FunctionId> {
        let exact = self.general.iter();
        let exact = exact.filter(|(_, general)| **general == function);
        let exact = exact.map(|(row, _)| *row);
        std::iter::once(function).chain(exact).collect()
    }

    pub fn find(&self, name: &str) -> Option<FunctionId> {
        self.ids.get(&name_of(name)).copied()
    }
}

fn analyze(sources: Vec<Source>, borders: Borders) -> Result<Project, AnalysisError> {
    let settings = Settings {
        analyze_dead_code: true,
        ..Settings::default()
    };
    let (composer, sources): (Vec<_>, Vec<_>) = sources
        .into_iter()
        .partition(|source| is_of_composer(&source.name));
    let files: Vec<File> = sources.into_par_iter().map(Source::into_file).collect();
    let development = Development::new(&composer, &files);
    let (codebase, mut functions) = scan(&files, &settings, borders.is_closed);
    let classes = Classes::new(&codebase, &functions, &development, borders);
    let mut sites = calls_of_parameters(&codebase, &functions, borders);
    let of_files = files
        .into_par_iter()
        .filter(|file| !(borders.is_closed)(&String::from_utf8_lossy(&file.name)))
        .map(|file| found_in(&file, classes.seen_from(file.id), &settings));
    let (mut accesses, mut defaults, mut trees) = (vec![], vec![], vec![]);
    for found in of_files.collect::<Result<Vec<_>, _>>()? {
        sites.extend(found.sites);
        accesses.extend(found.accesses);
        defaults.extend(found.defaults);
        trees.extend(found.trees);
    }
    let defaults = Defaults::new(&mut functions, defaults, &mut sites, &mut trees);
    sites.extend(reads_of_static_state(&codebase, &mut functions, &accesses));
    let classes = Classes::new(&codebase, &functions, &development, borders);
    let starts = (borders.methods_of_start)(&codebase).into_iter();
    let starts = starts.filter_map(|(class, name)| {
        let class = classes.find(class.as_bytes())?;
        Some((class, classes.method(class, name)?))
    });
    let clean_calls = CleanCalls::new(&functions, borders);
    let linked = link(classes, &clean_calls, defaults, sites, starts.collect());
    let families = Families::of(&codebase);
    drop(codebase);
    Ok(functions.into_project(linked, trees, families))
}

fn found_in(file: &File, classes: Classes, settings: &Settings) -> Result<Found, AnalysisError> {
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
    )
    .with_editor_artifacts();
    let mut result = AnalysisResult::new(SymbolReferences::new());
    let artifacts = analyzer.analyze_with_artifacts(program, &mut result)?;
    let mut body = Body::new(classes, &names, &artifacts, &result, file);
    body.walk(Node::Program(program));
    Ok(body.into_found())
}
