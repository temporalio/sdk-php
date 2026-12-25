mod assignment;
mod call;
mod check;
mod class;
mod control;
mod escape;
mod exception;
mod expression;
mod form;
mod function;
mod iteration;
mod jump;
mod literal;
mod operator;
mod place;
mod property;
mod statement;
mod text;
mod type_hint;

pub use function::is_auto_global;

use crate::declaration::{ClassDeclaration, Declaration, Flags, Shape, Signature};
use crate::language::{Mode, Operator};
use crate::late::{Base, Block, Callee, Instruction, Late, LatePlace, Passed, Place, Routine, Step};
use crate::source::{Compiled, Function, Notice, Problem};
use check::Symbols;
use indexmap::IndexSet;
use jump::{Control, Final, Pending};
use mago_database::file::File;
use mago_names::ResolvedNames;
use mago_names::kind::NameKind;
use mago_names::scope::NamespaceScope;
use mago_span::HasSpan;
use mago_syntax::cst::{Expression, Identifier, LocalIdentifier, Program};
use std::cell::{Cell, Ref, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use twa_ir::graph::{Argument, BlockId, Constant, End, FunctionId, Line, Link, Name, Operand, Parameter, Reach, Register, Slot};

pub struct Unit<'a> {
    names: &'a ResolvedNames<'a>,
    file: &'a File,
    path: Name,
    is_strict: Cell<bool>,
    namespace: RefCell<Name>,
    scope: RefCell<NamespaceScope>,
    anonymous: Cell<usize>,
    classes: RefCell<HashMap<u32, Rc<ClassDeclaration>>>,
    problem: RefCell<Option<Problem>>,
    symbols: RefCell<Symbols>,
    notices: RefCell<Vec<Notice>>,
    first: u32,
    functions: RefCell<Vec<Function>>,
}

#[derive(Clone, Default)]
struct Context {
    class: Option<Name>,
    is_trait: bool,
    has_parent: bool,
    function: Option<Name>,
    is_closure: bool,
    property: Option<Name>,
    uses_backing: Rc<Cell<bool>>,
}

struct Chain {
    end: BlockId,
    result: Register,
}

struct Builder<'u, 'a> {
    unit: &'u Unit<'a>,
    context: Context,
    shape: Shape,
    returns_reference: bool,
    blocks: Vec<Draft>,
    current: BlockId,
    registers: Register,
    handler: Option<BlockId>,
    abandon: Option<BlockId>,
    controls: Vec<Control>,
    guarded_from: usize,
    finals: Vec<Final>,
    labels: HashMap<Name, (BlockId, Vec<Control>)>,
    pending: Vec<Pending>,
    chain: Option<Chain>,
    absent: Operand,
    guard: Mode,
    slots: IndexSet<Name>,
    statics: IndexSet<Name>,
    has_object: bool,
    is_generator: bool,
    has_result: bool,
}

#[derive(Default)]
struct Draft {
    steps: Vec<Step>,
    end: Option<(End, Line)>,
    handler: Option<BlockId>,
    error: Option<Register>,
    abandon: Option<BlockId>,
}

fn name(bytes: &[u8]) -> Name {
    String::from_utf8_lossy(bytes).into()
}

pub fn program(program: &Program, names: &ResolvedNames, file: &File, path: &Name, first: u32) -> Result<Compiled, Problem> {
    let unit = Unit {
        names,
        file,
        path: path.clone(),
        is_strict: Cell::new(false),
        namespace: RefCell::new("".into()),
        scope: RefCell::new(NamespaceScope::global()),
        anonymous: Cell::new(first as usize),
        classes: RefCell::default(),
        problem: RefCell::default(),
        symbols: RefCell::default(),
        notices: RefCell::default(),
        first,
        functions: RefCell::default(),
    };
    unit.check_symbols(program.statements.as_slice());
    let mut builder = Builder::new(&unit, Context::default(), Shape::Main, false);
    builder.hoist(program.statements.as_slice());
    builder.top_statements(program.statements.as_slice());
    let line = file.line_number(program.source_text.len() as u32) + 1;
    let detail = builder.signature(Shape::Main, 1, line);
    let main = builder.finish("{main}".into(), detail, vec![], vec![]);
    match unit.problem.take() {
        Some(Problem::Fatal(line, message)) if !unit.notices.borrow().is_empty() => {
            return Err(Problem::Unknown(line, format!("a message before a compile error: {message}")));
        }
        Some(problem) => return Err(problem),
        None => {}
    }

    Ok(Compiled { main, functions: unit.functions.take(), notices: unit.notices.take() })
}

impl Unit<'_> {
    fn line(&self, node: &impl HasSpan) -> Line {
        self.file.line_number(node.span().start.offset) + 1
    }

    fn end_line(&self, node: &impl HasSpan) -> Line {
        self.file.line_number(node.span().end.offset.saturating_sub(1)) + 1
    }

    fn function(&self, id: FunctionId) -> Ref<'_, Function> {
        Ref::map(self.functions.borrow(), |functions| &functions[(id.0 - self.first) as usize])
    }

    fn fatal(&self, line: Line, message: impl Into<String>) {
        self.problem.borrow_mut().get_or_insert_with(|| Problem::Fatal(line, message.into()));
    }

    fn parse_error(&self, line: Line, message: impl Into<String>) {
        self.problem.borrow_mut().get_or_insert_with(|| Problem::Parse(line, message.into()));
    }

    fn unknown(&self, line: Line, reason: impl Into<String>) {
        self.problem.borrow_mut().get_or_insert_with(|| Problem::Unknown(line, reason.into()));
    }

    fn notice(&self, line: Line, level: &'static str, message: String) {
        self.notices.borrow_mut().push(Notice { line, level, message });
    }

    fn resolved(&self, identifier: &Identifier) -> Name {
        let resolved = self.names.resolve(identifier).unwrap_or_else(|| identifier.value());

        name(resolved.strip_prefix(b"\\").unwrap_or(resolved))
    }

    fn trait_name(&self, identifier: &Identifier) -> Name {
        name(&self.scope.borrow().resolve(NameKind::Default, identifier.value()).0)
    }

    fn declared(&self, identifier: &LocalIdentifier) -> Name {
        let namespace = self.namespace.borrow();
        let local = name(identifier.value);

        if namespace.is_empty() { local } else { format!("{namespace}\\{local}").into() }
    }

    fn fallback(&self, identifier: &Identifier) -> Option<Name> {
        match identifier {
            Identifier::Local(local) => (!self.names.is_imported(identifier) && !self.namespace.borrow().is_empty()).then(|| name(local.value)),
            Identifier::Qualified(_) | Identifier::FullyQualified(_) => None,
        }
    }
}

impl<'u, 'a> Builder<'u, 'a> {
    fn new(unit: &'u Unit<'a>, context: Context, shape: Shape, returns_reference: bool) -> Self {
        Self {
            unit,
            context,
            shape,
            returns_reference,
            blocks: vec![Draft::default()],
            current: 0,
            registers: 0,
            handler: None,
            abandon: None,
            controls: vec![],
            guarded_from: 0,
            finals: vec![],
            labels: HashMap::new(),
            pending: vec![],
            chain: None,
            absent: Operand::NULL,
            guard: Mode::Value,
            slots: IndexSet::new(),
            statics: IndexSet::new(),
            has_object: false,
            is_generator: false,
            has_result: false,
        }
    }

    fn finish(mut self, name: Name, signature: Signature, captures: Vec<Parameter>, parameters: Vec<Parameter>) -> FunctionId {
        let line = signature.end_line;
        let value = self.checked(Operand::ABSENT, line);
        self.end(End::Return(value), line);
        self.finish_jumps();
        self.finish_finals();
        if self.is_generator {
            self.blocks.iter_mut().flat_map(|block| &mut block.steps).for_each(remove_result_check);
        }
        let block = |Draft { steps, end, handler, error, abandon }| {
            let (end, line) = end.unwrap_or((End::Return(Operand::ABSENT), line));

            Block { steps, end, line, handler, error, abandon }
        };
        let routine = Routine {
            name,
            receiver: self.slots.get_index_of("this"),
            slots: self.slots.into_iter().collect(),
            captures,
            parameters,
            is_coroutine: self.is_generator,
            registers: self.registers,
            blocks: self.blocks.into_iter().map(block).collect(),
        };
        let mut functions = self.unit.functions.borrow_mut();
        functions.push(Function { routine: Rc::new(routine), signature: Rc::new(signature) });

        FunctionId(self.unit.first + functions.len() as u32 - 1)
    }

    fn signature(&self, shape: Shape, line: Line, end_line: Line) -> Signature {
        Signature {
            shape,
            path: self.unit.path.clone(),
            line,
            end_line,
            flags: Flags::default(),
            is_strict: self.unit.is_strict.get(),
            has_object: self.has_object,
            returns_reference: self.returns_reference,
            parameters: vec![],
            result: None,
            attributes: vec![],
        }
    }

    fn value_routine(&self, expression: &Expression) -> FunctionId {
        let line = self.unit.line(expression);
        let mut builder = Builder::new(self.unit, self.context.clone(), Shape::Value, false);
        let value = builder.expression(expression);
        builder.end(End::Return(value), line);
        let signature = builder.signature(Shape::Value, line, line);

        builder.finish("{constant}".into(), signature, vec![], vec![])
    }

    fn slot(&mut self, name: Name) -> Slot {
        self.slots.insert_full(name).0
    }

    fn is_receiver(&self, base: &Base) -> bool {
        matches!(base, Base::Slot(slot) if self.slots[*slot] == "this".into())
    }

    fn register(&mut self) -> Register {
        self.registers += 1;

        self.registers - 1
    }

    fn block(&mut self) -> BlockId {
        self.blocks.push(Draft::default());

        self.blocks.len() - 1
    }

    fn start(&mut self, block: BlockId) {
        self.blocks[block].handler = self.handler;
        self.blocks[block].abandon = self.abandon;
        self.current = block;
    }

    fn end(&mut self, end: End, line: Line) {
        self.blocks[self.current].end = Some((end, line));
        let next = self.block();
        self.start(next);
    }

    fn jump(&mut self, target: BlockId, line: Line) {
        self.end(End::Jump(target), line);
    }

    fn jump_into(&mut self, target: BlockId, line: Line) {
        self.jump(target, line);
        self.start(target);
    }

    fn branch(&mut self, condition: Operand, then: BlockId, otherwise: BlockId, line: Line) {
        self.end(End::Branch { condition, then, otherwise }, line);
    }

    fn truth(&mut self, condition: Operand, line: Line) -> Operand {
        self.compute(Operator::ToBool, vec![condition], line)
    }

    fn emit_into(&mut self, into: Register, instruction: impl Into<Instruction>, line: Line) {
        self.blocks[self.current].steps.push(Step { into: Some(into), instruction: instruction.into(), line });
    }

    fn emit(&mut self, instruction: impl Into<Instruction>, line: Line) -> Operand {
        let into = self.register();
        self.emit_into(into, instruction, line);

        Operand::Register(into)
    }

    fn compute(&mut self, operator: Operator, operands: Vec<Operand>, line: Line) -> Operand {
        self.emit(Instruction::Compute(operator.row(), operands), line)
    }

    fn copy_into(&mut self, into: Register, value: Operand, line: Line) {
        self.emit_into(into, Instruction::Compute(Operator::Copy.row(), vec![value]), line);
    }

    fn frozen(&mut self, value: Operand, line: Line) -> Operand {
        match value {
            Operand::Slot(_) => self.compute(Operator::Copy, vec![value], line),
            Operand::Register(_) | Operand::Constant(_) | Operand::Function(_) => value,
        }
    }

    fn load(&mut self, place: Place, mode: Mode, line: Line) -> Operand {
        let is_property = match place.links.last() {
            Some(link) => matches!(link, Link::Field(_)),
            None => matches!(place.base, Base::Late(LatePlace::ClassField { .. })),
        };
        let mode = if mode == Mode::Value && is_property { Mode::Property } else { mode };
        self.emit(Instruction::Load(place, mode.row()), line)
    }

    fn print(&mut self, value: Operand, line: Line) {
        self.compute(Operator::Echo, vec![value], line);
    }

    fn store(&mut self, place: Place, value: Operand, line: Line) -> Operand {
        self.emit(Instruction::Store(place, value), line)
    }

    fn call_one(&mut self, callee: Callee, value: Operand, line: Line) -> Operand {
        let target = self.emit(Late::Prepare(callee), line);
        let argument = self.emit(Late::Pass { target: target.clone(), position: 0, name: None, passed: Passed::Value(value) }, line);

        self.emit(Instruction::Call(target, vec![Argument::Value(argument)]), line)
    }

    fn unknown(&mut self, kind: &str, reason: &str, reach: Reach<Late>, line: Line) -> Operand {
        self.emit(Instruction::Unknown { kind: kind.into(), reason: reason.into(), reach }, line)
    }

    fn declare(&mut self, declaration: Declaration, operand: Option<Operand>, line: Line) {
        self.emit(Late::Declare(Rc::new(declaration), operand), line);
    }
}

fn remove_result_check(step: &mut Step) {
    if let Instruction::Late(Late::Result(value)) = &step.instruction {
        let value = if *value == Operand::ABSENT { Operand::NULL } else { value.clone() };
        step.instruction = Instruction::Compute(Operator::Copy.row(), vec![value]);
    }
}

fn constant_text(operand: &Operand) -> Option<Name> {
    match operand {
        Operand::Constant(Constant::Text(text)) => Some(name(text)),
        Operand::Constant(_) | Operand::Register(_) | Operand::Slot(_) | Operand::Function(_) => None,
    }
}
