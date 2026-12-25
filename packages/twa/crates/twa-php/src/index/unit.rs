use super::definition::{Definition, definitions};
use super::source::Origin;
use crate::declaration::{ClassDeclaration, Declaration};
use crate::late::{Instruction, Late};
use crate::source::Compiled;
use std::ops::Range;
use std::rc::Rc;
use twa_ir::graph::{FunctionId, Name};

pub struct Unit {
    pub path: Name,
    pub origin: Origin,
    pub main: FunctionId,
    pub routines: Range<u32>,
    pub classes: Vec<Rc<ClassDeclaration>>,
    pub functions: Vec<(Name, FunctionId)>,
    pub constants: Vec<Definition>,
}

impl Unit {
    pub fn of(compiled: &Compiled, path: Name, origin: Origin, first: u32) -> Self {
        let mut unit = Self {
            path,
            origin,
            main: compiled.main,
            routines: first..first + compiled.functions.len() as u32,
            classes: vec![],
            functions: vec![],
            constants: vec![],
        };
        for (id, function) in (first..).zip(&compiled.functions) {
            unit.constants.extend(definitions(FunctionId(id), &function.routine.blocks));
        }
        let blocks = compiled.functions.iter().flat_map(|function| &function.routine.blocks);
        for step in blocks.flat_map(|block| &block.steps) {
            let Instruction::Late(Late::Declare(declaration, _)) = &step.instruction else { continue };
            match &**declaration {
                Declaration::Class(class) | Declaration::EarlyClass(class) => {
                    if !unit.classes.iter().any(|known| Rc::ptr_eq(known, class)) {
                        unit.classes.push(class.clone());
                    }
                }
                Declaration::Function(id) => unit.functions.push((compiled.functions[(id.0 - first) as usize].routine.name.clone(), *id)),
                Declaration::Constant(_) => {}
            }
        }

        unit
    }

    pub fn named(&self, name: &str) -> Vec<&Rc<ClassDeclaration>> {
        self.classes.iter().filter(|class| class.name.eq_ignore_ascii_case(name)).collect()
    }
}
