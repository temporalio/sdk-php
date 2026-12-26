use super::id;
use crate::graph::{Function, Place};
use crate::ir::{self, Ir};
use std::collections::HashMap;
use std::sync::Arc;

pub fn functions(ir: &Ir) -> Vec<Function> {
    let mut files: HashMap<&str, Arc<str>> = HashMap::new();
    let functions = ir.functions.iter().map(|function| Function {
        name: name(function),
        place: function.file.as_deref().map(|file| Place {
            file: Arc::clone(files.entry(file).or_insert_with(|| Arc::from(file))),
            line: function.line,
        }),
        container: function.container.map(id),
    });
    functions.collect()
}

fn name(function: &ir::Function) -> String {
    match function.name.split_once(':') {
        Some((outer, place)) => format!("{{closure:{outer}:{}}}", place.replace('.', ":")),
        None => function.name.clone(),
    }
}
