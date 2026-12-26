use super::graph::graph;
use super::infected::infection;
use super::roots::workflows;
use crate::graph::{FunctionId, Place};
use crate::ir::{Ir, Origin};
use crate::program::Program;
use crate::texts::Texts;
use std::error::Error;
use std::path::Path;
use std::sync::Arc;

pub fn is_go(folder: &Path) -> bool {
    let has = |file| folder.join(file).is_file();
    (has("go.mod") || has("go.work")) && !has("composer.json")
}

pub fn program(_: &Path) -> Result<Program, Box<dyn Error + Send + Sync>> {
    Err("twa does not read Go projects yet".into())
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
    for call in &ir.calls {
        let file = ir.functions[call.caller as usize].file.as_deref();
        if let (Some(file), Some(text)) = (file, &call.text) {
            let (file, line) = (Arc::from(file), call.line);
            texts.add_line(&Place { file, line }, text);
        }
    }
    texts
}
