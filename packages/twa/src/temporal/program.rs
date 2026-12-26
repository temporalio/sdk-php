use super::infected::infected;
use super::{BORDERS, go, workflows};
use crate::graph::FunctionId;
use crate::php::{Project, sources};
use crate::program::Program;
use crate::texts::Texts;
use std::error::Error;
use std::path::Path;

pub fn program(folder: &Path) -> Result<Program, Box<dyn Error + Send + Sync>> {
    if go::is_go(folder) {
        return go::program(folder);
    }
    let (project, texts) = project(folder)?;
    Ok(program_of(project, texts))
}

pub fn project(folder: &Path) -> Result<(Project, Texts), Box<dyn Error + Send + Sync>> {
    let sources = sources(folder)?;
    let mut texts = Texts::default();
    for source in sources.iter().filter(|source| !source.is_of_a_package()) {
        texts.add(&source.name, &String::from_utf8_lossy(&source.text));
    }
    Ok((Project::read(sources, BORDERS)?, texts))
}

pub fn program_of(project: Project, texts: Texts) -> Program {
    let functions = (0..project.graph.functions().len()).map(FunctionId::new);
    Program {
        own: functions.filter(|row| project.is_own(*row)).collect(),
        workflows: workflows(&project),
        infected: infected(&project),
        graph: project.graph,
        texts,
    }
}
