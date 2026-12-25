use super::Index;
use super::missing::Missing;
use super::scope::Scope;
use super::value::Value;
use crate::declaration::Declaration;
use crate::late::{Block, Callee, Instruction, Late, Passed, Step};
use std::collections::HashMap;
use twa_ir::graph::{Argument, BlockId, Constant, FunctionId, Name, Operand, Register};

const DEFINE: &str = "define";
const LONGEST_CHAIN: usize = 100;

pub struct Definition {
    pub name: Name,
    pub function: FunctionId,
    pub block: BlockId,
    pub step: usize,
    pub value: Operand,
}

pub(super) fn definitions(function: FunctionId, blocks: &[Block]) -> Vec<Definition> {
    let mut all = vec![];
    for (block, content) in blocks.iter().enumerate() {
        let found = content.steps.iter().enumerate().filter_map(|(step, own)| Some((step, defined(own, &content.steps[..step])?)));
        all.extend(found.map(|(step, (name, value))| Definition { name, function, block, step, value }));
    }

    all
}

fn defined(step: &Step, before: &[Step]) -> Option<(Name, Operand)> {
    if let Instruction::Late(Late::Declare(declaration, Some(value))) = &step.instruction
        && let Declaration::Constant(name) = &**declaration
    {
        return Some((name.clone(), value.clone()));
    }
    let Instruction::Call(Operand::Register(target), arguments) = &step.instruction else { return None };
    let [Argument::Value(Operand::Register(name)), Argument::Value(value), ..] = &arguments[..] else { return None };
    let made: HashMap<Register, &Late> = before.iter().filter_map(late).collect();
    let Late::Prepare(Callee::Function(names)) = made.get(target)? else { return None };
    let Late::Pass { passed: Passed::Value(Operand::Constant(Constant::Text(name))), .. } = made.get(name)? else { return None };
    let is_define = names.last()?.trim_start_matches('\\').eq_ignore_ascii_case(DEFINE);

    is_define.then(|| (String::from_utf8_lossy(name).trim_start_matches('\\').into(), value.clone()))
}

fn late(step: &Step) -> Option<(Register, &Late)> {
    match (&step.instruction, step.into) {
        (Instruction::Late(late), Some(into)) => Some((into, late)),
        _ => None,
    }
}

fn is_name(name: &str, other: &str) -> bool {
    let split = |name: &str| name.rsplit_once('\\').map_or((String::new(), name.to_owned()), |(space, last)| (space.to_ascii_lowercase(), last.to_owned()));

    split(name) == split(other)
}

impl Index {
    pub fn is_defined_later(&self, function: FunctionId, place: (BlockId, usize), names: &[Name]) -> bool {
        let Ok(unit) = self.file(&self.routine(function).signature.path) else { return false };
        let is_own = |definition: &&Definition| definition.function == function && names.iter().any(|name| is_name(&definition.name, name));
        let mut own = unit.constants.iter().filter(is_own).peekable();

        own.peek().is_some() && own.all(|definition| (definition.block, definition.step) >= place)
    }

    pub fn global_constant(&self, name: &str) -> Vec<Value> {
        let place = (Name::default(), Name::from(name));
        let is_endless = self.evaluating.borrow().len() == LONGEST_CHAIN || self.evaluating.borrow().contains(&place);
        if is_endless {
            return vec![Value::Missing(Missing::Endless(name.into()))];
        }
        self.evaluating.borrow_mut().push(place);
        let mut values = vec![];
        for source in self.constant_places(name) {
            let Ok(unit) = self.unit(&source) else { continue };
            for definition in unit.constants.iter().filter(|definition| is_name(&definition.name, name)) {
                values.push(self.value_before(definition, &Scope { class: "".into(), parent: None }));
            }
        }
        self.evaluating.borrow_mut().pop();

        values
    }
}
