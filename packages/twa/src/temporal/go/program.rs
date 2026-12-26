use super::driver;
use super::graph::graph;
use super::infected::infection;
use super::roots::workflows;
use crate::graph::{FunctionId, Place};
use crate::ir::{Ir, Origin, PackageError};
use crate::program::Program;
use crate::texts::Texts;
use std::error::Error;
use std::path::Path;
use std::sync::Arc;

pub fn is_go(folder: &Path) -> bool {
    let has = |file| folder.join(file).is_file();
    (has("go.mod") || has("go.work")) && !has("composer.json")
}

pub fn program(folder: &Path) -> Result<Program, Box<dyn Error + Send + Sync>> {
    let ir = driver::ir(folder)?;
    let program = program_of(&ir);
    match ir.errors.first() {
        Some(error) if program.workflows.count == 0 => Err(sentence(error).into()),
        _ => Ok(program),
    }
}

fn sentence(error: &PackageError) -> String {
    let file = error.file.as_deref().unwrap_or(&error.package);
    let line = error.line.map_or(String::new(), |line| format!(":{line}"));
    format!(
        "Go does not compile the project: {file}{line}: {}",
        error.text
    )
}

pub fn program_of(ir: &Ir) -> Program {
    let functions = || {
        let functions = ir.functions.iter().enumerate();
        functions.map(|(row, function)| (FunctionId::new(row), function))
    };
    let own = functions().filter(|(_, function)| function.origin == Origin::Own);
    let infected = functions().filter_map(|(row, it)| Some((row, infection(&it.name)?)));
    Program {
        graph: graph(ir),
        own: own.map(|(row, _)| row).collect(),
        workflows: workflows(ir),
        infected: infected.collect(),
        texts: texts(ir),
    }
}

fn texts(ir: &Ir) -> Texts {
    let mut texts = Texts::default();
    let calls = ir.calls.iter().map(|it| (it.caller, it.line, &it.text));
    let stored = ir.stored.iter().map(|it| (it.caller, it.line, &it.text));
    for (caller, line, text) in calls.chain(stored) {
        let file = ir.functions[caller as usize].file.as_deref();
        if let (Some(file), Some(text)) = (file, text) {
            let file = Arc::from(file);
            texts.add_line(&Place { file, line }, text);
        }
    }
    texts
}
