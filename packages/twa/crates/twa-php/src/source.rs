use crate::declaration::Signature;
use crate::late::Routine;
use crate::lower;
use crate::permitted::is_permitted;
use mago_allocator::LocalArena;
use mago_database::file::File;
use mago_names::resolver::NameResolver;
use mago_php_version::PHPVersion;
use mago_semantics::SemanticsChecker;
use mago_span::HasSpan;
use mago_syntax::parser::parse_file;
use std::rc::Rc;
use twa_ir::graph::{FunctionId, Line, Name};

pub enum Problem {
    Unknown(Line, String),
    Fatal(Line, String),
    Parse(Line, String),
}

pub struct Notice {
    pub line: Line,
    pub level: &'static str,
    pub message: String,
}

impl Notice {
    pub fn number(&self) -> i64 {
        if self.level == "Warning" { 2 } else { 8192 }
    }
}

pub struct Function {
    pub routine: Rc<Routine>,
    pub signature: Rc<Signature>,
}

pub struct Compiled {
    pub main: FunctionId,
    pub functions: Vec<Function>,
    pub notices: Vec<Notice>,
}

pub fn compile(source: &[u8], path: &Name, first: u32) -> Result<Compiled, Problem> {
    let arena = LocalArena::new();
    let file = File::ephemeral(path.as_bytes().to_vec().into(), source.to_vec().into());
    let program = parse_file(&arena, &file);
    if let Some(error) = program.errors.first() {
        let line = file.line_number(error.span().start.offset) + 1;
        return Err(Problem::Unknown(line, format!("the parser does not accept the source: {error}")));
    }
    let names = NameResolver::new(&arena).resolve(program);
    let compiled = lower::program(program, &names, &file, path, first)?;
    if let Some(issue) = SemanticsChecker::new(PHPVersion::LATEST).check(&file, program, &names).iter().find(|issue| !is_permitted(&issue.message)) {
        let line = issue.annotations.first().map_or(0, |annotation| file.line_number(annotation.span.start.offset) + 1);
        return Err(Problem::Unknown(line, format!("PHP does not compile the source: {}", issue.message)));
    }

    Ok(compiled)
}
