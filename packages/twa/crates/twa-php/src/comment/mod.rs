mod hint;
mod tags;

use crate::declaration::Type;
use mago_allocator::LocalArena;
use mago_database::file::File;
use mago_names::scope::NamespaceScope;
use mago_span::HasSpan;
use mago_syntax::comments::docblock::get_docblock_before_position;
use mago_syntax::cst::{Class, Enum, Function, Interface, Method, Namespace, Program, Trait, Use};
use mago_syntax::parser::parse_file;
use mago_syntax::walker::MutWalker;
use std::collections::HashMap;
use tags::Tags;
use twa_ir::graph::{Line, Name};

#[derive(Clone, Debug, PartialEq)]
pub struct Claim {
    pub hint: Type,
    pub tag: &'static str,
    pub line: Line,
}

#[derive(Default)]
pub struct Claims {
    results: HashMap<(Line, String), Claim>,
    methods: HashMap<(String, String), Claim>,
}

impl Claims {
    pub fn read(source: &[u8], path: &str) -> Self {
        let arena = LocalArena::new();
        let file = File::ephemeral(path.as_bytes().to_vec().into(), source.to_vec().into());
        let program = parse_file(&arena, &file);
        let mut reader = Reader { program, file: &file, scope: NamespaceScope::global(), names: vec![], claims: Self::default() };
        Walk.walk_program(program, &mut reader);

        reader.claims
    }

    pub fn result(&self, line: Line, name: &str) -> Option<&Claim> {
        self.results.get(&(line, name.to_ascii_lowercase()))
    }

    pub fn method(&self, class: &str, name: &str) -> Option<&Claim> {
        self.methods.get(&(class.to_ascii_lowercase(), name.to_ascii_lowercase()))
    }
}

struct Walk;

struct Reader<'a> {
    program: &'a Program<'a>,
    file: &'a File,
    scope: NamespaceScope,
    names: Vec<Name>,
    claims: Claims,
}

impl Reader<'_> {
    fn tags(&self, item: &impl HasSpan, outer: &[Name]) -> Option<Tags> {
        let comment = get_docblock_before_position(self.program.trivia.as_slice(), item.span().start.offset)?;

        Some(Tags::read(comment, self.file, &self.scope, outer))
    }

    fn enter(&mut self, class: &impl HasSpan, name: &[u8]) {
        let name = String::from_utf8_lossy(&self.scope.qualify_name(name)).to_ascii_lowercase();
        let tags = self.tags(class, &[]).unwrap_or_default();
        for (method, claim) in tags.methods {
            self.claims.methods.entry((name.clone(), method.to_ascii_lowercase())).or_insert(claim);
        }
        self.names = tags.names;
    }

    fn result(&mut self, item: &impl HasSpan, function: &impl HasSpan, name: &[u8]) {
        if let Some(claim) = self.tags(item, &self.names.clone()).and_then(|tags| tags.result) {
            let line = self.file.line_number(function.span().start.offset) + 1;
            self.claims.results.insert((line, String::from_utf8_lossy(name).to_ascii_lowercase()), claim);
        }
    }
}

impl<'a> MutWalker<'a, 'a, Reader<'_>> for Walk {
    fn walk_in_namespace(&mut self, namespace: &'a Namespace<'a>, reader: &mut Reader<'_>) {
        reader.scope = namespace.name.as_ref().map_or_else(NamespaceScope::global, |name| NamespaceScope::for_namespace(name.value()));
    }

    fn walk_in_use(&mut self, item: &'a Use<'a>, reader: &mut Reader<'_>) {
        reader.scope.populate_from_use(item);
    }

    fn walk_in_class(&mut self, class: &'a Class<'a>, reader: &mut Reader<'_>) {
        reader.enter(class, class.name.value);
    }

    fn walk_in_interface(&mut self, class: &'a Interface<'a>, reader: &mut Reader<'_>) {
        reader.enter(class, class.name.value);
    }

    fn walk_in_trait(&mut self, class: &'a Trait<'a>, reader: &mut Reader<'_>) {
        reader.enter(class, class.name.value);
    }

    fn walk_in_enum(&mut self, class: &'a Enum<'a>, reader: &mut Reader<'_>) {
        reader.enter(class, class.name.value);
    }

    fn walk_in_method(&mut self, method: &'a Method<'a>, reader: &mut Reader<'_>) {
        reader.result(method, &method.function, method.name.value);
    }

    fn walk_in_function(&mut self, function: &'a Function<'a>, reader: &mut Reader<'_>) {
        reader.result(function, function, function.name.value);
    }
}
