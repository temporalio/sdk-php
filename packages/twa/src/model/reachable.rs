use crate::compiler::Compiler;
use crate::tla;
use indexmap::IndexMap;
use std::collections::HashSet;

pub(super) fn reachable(compiler: &mut Compiler) -> Vec<String> {
    let finals: IndexMap<String, String> = compiler.blocks.keys().map(|name| (name.clone(), skip_jumps(name, compiler))).collect();
    for block in compiler.blocks.values_mut() {
        for target in &mut block.targets {
            let last = &finals[target.as_str()];
            for (name, value) in &mut block.exit {
                if matches!(*name, "next" | "catch") {
                    *value = value.replace(&tla::string(target), &tla::string(last));
                }
            }
            target.clone_from(last);
        }
    }

    let mut visited = HashSet::new();
    let mut queue: Vec<_> = compiler.routines.iter().map(|routine| routine.entry.clone()).collect();
    while let Some(name) = queue.pop() {
        if visited.insert(name.clone()) {
            queue.extend(compiler.blocks[&name].targets.iter().cloned());
        }
    }

    compiler.blocks.keys().filter(|name| visited.contains(*name)).cloned().collect()
}

fn skip_jumps(name: &str, compiler: &Compiler) -> String {
    let mut seen = HashSet::new();
    let mut name = name;
    while seen.insert(name) && compiler.blocks[name].is_jump() {
        name = &compiler.blocks[name].targets[0];
    }

    name.into()
}
