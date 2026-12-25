mod access;
mod arrays;
mod attributes;
mod calls;
mod classes;
mod constants;
mod doc;
mod dynamic;
mod expressions;
mod functions;
mod hint;
mod hook;
mod invalid;
mod members;
mod named_values;
mod names;
mod operators;
mod references;
mod source;
mod statements;
mod statics;
mod strings;
mod unpacked_lists;

use crate::ast::{At, Class, Expr, Node};
use crate::callable_place::Caller;
use crate::error::{Action, Error, Result, read_file};
use constants::collect_constants;
use invalid::{class_spans, contains, invalid_offsets};
use mago_allocator::LocalArena;
use mago_database::file::File;
use mago_names::ResolvedNames;
use mago_names::resolver::NameResolver;
use mago_syntax::cst::{self};
use mago_syntax::parser::parse_file;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::collections::HashSet;
use std::path::Path;
use std::rc::Rc;

pub use classes::ANONYMOUS;
pub use hook::getter_name;
pub(crate) use invalid::readable;
pub use operators::is_repeatable;
pub use references::REFERENCE_KEY;

pub(crate) const NOT_UTF8: &str = "text that is not valid UTF-8";

struct Lowering<'a> {
    file: &'a File,
    path: Rc<str>,
    invalid: Vec<u32>,
    outside: Option<u32>,
    names: &'a ResolvedNames<'a>,
    constants: HashMap<String, &'a cst::Expression<'a>>,
    trivia: &'a [cst::Trivia<'a>],
    imports: RefCell<(String, HashMap<String, String>)>,
    expanding: RefCell<Vec<String>>,
    unpacked: RefCell<HashMap<String, usize>>,
    named: RefCell<HashMap<String, Vec<Expr>>>,
    callers: RefCell<HashMap<String, Caller>>,
    hidden: RefCell<(String, HashSet<String>)>,
    texts: RefCell<HashMap<String, Expr>>,
    has_unknown_name: Cell<bool>,
    statics: RefCell<Vec<String>>,
    references: RefCell<HashMap<String, Vec<Option<String>>>>,
    elements: RefCell<HashMap<String, Node>>,
    tries: Cell<usize>,
    anonymous: RefCell<Vec<(u32, Class)>>,
    nested: RefCell<Option<At>>,
    misordered: RefCell<Option<(At, &'static str)>>,
    yielded_keys: RefCell<HashMap<u32, Expr>>,
}

#[derive(Default)]
pub struct Functions {
    pub listed: Vec<String>,
    pub conditional: Vec<String>,
}

pub fn parse(path: &Path, project: &Path) -> Result<(Vec<Class>, Functions)> {
    parse_text(read_file(path)?, path, project)
}

pub fn parse_text(content: Vec<u8>, path: &Path, project: &Path) -> Result<(Vec<Class>, Functions)> {
    let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let arena = LocalArena::new();
    let file = File::ephemeral(name.clone().into_bytes().into(), content.into());
    let program = parse_file(&arena, &file);
    let relative: Rc<str> = path.strip_prefix(project).unwrap_or(path).to_string_lossy().into();
    readable(program, &file, &relative)?;
    let names = NameResolver::new(&arena).resolve(program);
    let mut constants = HashMap::new();
    collect_constants(program.statements.as_slice(), &names, &mut constants);
    let invalid = invalid_offsets(&file.contents, program.trivia.as_slice());
    let mut classes_spans = vec![];
    class_spans(program.statements.as_slice(), &mut classes_spans);
    let outside = invalid.iter().copied().find(|offset| !classes_spans.iter().any(|span| contains(span, *offset)));
    let lowering = Lowering {
        file: &file,
        path: relative,
        invalid,
        outside,
        names: &names,
        constants,
        trivia: program.trivia.as_slice(),
        imports: RefCell::default(),
        expanding: RefCell::default(),
        unpacked: RefCell::default(),
        named: RefCell::default(),
        callers: RefCell::default(),
        hidden: RefCell::default(),
        texts: RefCell::default(),
        has_unknown_name: Cell::default(),
        statics: RefCell::default(),
        references: RefCell::default(),
        elements: RefCell::default(),
        tries: Cell::default(),
        anonymous: RefCell::default(),
        nested: RefCell::default(),
        misordered: RefCell::default(),
        yielded_keys: RefCell::default(),
    };
    let mut classes = Vec::new();
    let mut functions = Functions::default();
    lowering.classes(program.statements.as_slice(), &mut classes, &mut functions);
    classes.extend(lowering.anonymous.take().into_iter().map(|(_, class)| class));
    if let Some(at) = lowering.nested.take() {
        return Err(Error::nested(&at));
    }
    if let Some((at, message)) = lowering.misordered.take() {
        return Err(Error::refused(&at, format!("PHP does not compile the call: {message}"), &Action::Do("Correct the order of the arguments")));
    }

    Ok((classes, functions))
}
