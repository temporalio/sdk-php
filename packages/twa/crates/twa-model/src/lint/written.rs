use twa_ir::graph::{Constant, FunctionId, Instruction, Line, Operand};
use twa_ir::value::Classes;
use twa_php::bind::Bind;
use twa_php::language;
use twa_php::late::{Callee, ClassReference, Late, Step};

const NEW: &str = "new ";
const CALL: &str = "()";
const CONSTRUCTOR: &str = "__construct";

struct Called<'a> {
    bind: &'a Bind<'a>,
    class: &'a str,
    method: &'a str,
}

pub(super) fn written(bind: &Bind<'_>, function: FunctionId, line: Line, construct: String) -> String {
    let Some((class, method)) = parts(&construct) else { return construct };
    let called = Called { bind, class, method };
    let source = bind.source(function);
    let routine = bind.made(source).is_none().then(|| bind.index.routine(source).routine.clone());
    let mut steps = routine.iter().flat_map(|routine| &routine.blocks).flat_map(|block| &block.steps).filter(|step| step.line == line);

    steps.find_map(|step| called.in_source(callee(step)?)).or_else(|| called.declared()).unwrap_or(construct)
}

impl Called<'_> {
    fn in_source(&self, callee: &Callee) -> Option<String> {
        match callee {
            Callee::New(ClassReference::Named(class)) => self.shown(class, CONSTRUCTOR),
            Callee::ClassMethod { class: ClassReference::Named(class), name } | Callee::Above { class, name, .. } => self.shown(class, &text(name)?),
            Callee::Method { name, .. } => self.shown(language::original(self.class), &text(name)?),
            _ => None,
        }
    }

    fn declared(&self) -> Option<String> {
        let class = self.bind.index.class(self.class).ok()?;
        let method = class.method(self.method).ok()??;

        self.shown(class.name(), &method.name)
    }

    fn shown(&self, class: &str, method: &str) -> Option<String> {
        let is_called = method.eq_ignore_ascii_case(self.method) && self.bind.is_a(class, self.class);

        is_called.then(|| if method == CONSTRUCTOR { format!("{NEW}{class}{CALL}") } else { format!("{class}::{method}{CALL}") })
    }
}

fn parts(construct: &str) -> Option<(&str, &str)> {
    let name = construct.strip_suffix(CALL)?;

    name.strip_prefix(NEW).map(|class| (class, CONSTRUCTOR)).or_else(|| name.split_once("::"))
}

fn callee(step: &Step) -> Option<&Callee> {
    match &step.instruction {
        Instruction::Late(Late::Call(called)) => Some(&called.callee),
        Instruction::Late(Late::Prepare(callee)) => Some(callee),
        _ => None,
    }
}

fn text(name: &Operand) -> Option<String> {
    match name {
        Operand::Constant(Constant::Text(name)) => String::from_utf8(name.to_vec()).ok(),
        _ => None,
    }
}
