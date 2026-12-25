use mago_allocator::LocalArena;
use mago_database::file::File;
use mago_span::{HasSpan, Span};
use mago_syntax::cst::{ClassLikeMemberSelector, Expression, Node, Variable};
use mago_syntax::parser::parse_file;
use twa_ir::graph::Line;

const BEFORE: &str = " before ";
const IN: &str = " in ";
const CALL: &str = "()";
const SEPARATORS: [char; 4] = ['\\', ':', '>', ' '];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    pub column: u32,
    pub start: u32,
    pub end: u32,
}

struct Named<'a> {
    name: &'a [u8],
    place: Span,
    whole: Span,
}

pub fn position(source: &[u8], line: Line, construct: &str) -> Position {
    let arena = LocalArena::new();
    let file = File::ephemeral(b"".into(), source.to_vec().into());
    let number = |span: Span| file.line_number(span.start.offset) + 1;
    let name = name(construct).as_bytes();
    let is_construct = |named: &Named| number(named.place) == line && named.name.eq_ignore_ascii_case(name);
    let from = file.lines[line as usize - 1];
    let program = Node::Program(parse_file(&arena, &file));
    let construct = found(program, &|node| named(node).filter(is_construct)).or_else(|| found(program, &|node| text_of(node).filter(is_construct)));
    let construct = construct.map(|span| (span.start.offset.max(from), span.end.offset));
    let (start, end) = construct.unwrap_or_else(|| text(source, from));

    Position { column: start - from + 1, start, end }
}

fn name(construct: &str) -> &str {
    let construct = construct.split(BEFORE).next().unwrap_or(construct);
    let construct = construct.rsplit(IN).next().unwrap_or(construct);

    construct.strip_suffix(CALL).unwrap_or(construct).rsplit(SEPARATORS).next().unwrap_or(construct)
}

fn found<'ast, 'a>(node: Node<'ast, 'a>, construct: &dyn Fn(&Node<'ast, 'a>) -> Option<Named<'a>>) -> Option<Span> {
    construct(&node).map(|named| named.whole).or_else(|| node.children().into_iter().find_map(|child| found(child, construct)))
}

fn text_of<'a>(node: &Node<'_, 'a>) -> Option<Named<'a>> {
    match node {
        Node::LiteralString(text) => text.value.map(|name| Named { name, place: text.span, whole: text.span }),
        _ => None,
    }
}

fn named<'a>(node: &Node<'_, 'a>) -> Option<Named<'a>> {
    let whole = node.span();
    let member = |selector: &ClassLikeMemberSelector<'a>| match selector {
        ClassLikeMemberSelector::Identifier(name) => Some(Named { name: name.value, place: name.span, whole }),
        _ => None,
    };
    let at_the_start = |name| Some(Named { name, place: whole, whole });

    match node {
        Node::FunctionCall(call) => class(call.function).map(|name| Named { name, place: call.function.span(), whole: call.function.span() }),
        Node::FunctionPartialApplication(function) => class(function.function).map(|name| Named { name, place: whole, whole }),
        Node::MethodPartialApplication(method) => member(&method.method),
        Node::StaticMethodPartialApplication(method) => member(&method.method),
        Node::Instantiation(new) => class(new.class).map(|name| Named { name, place: new.class.span(), whole }),
        Node::MethodCall(call) => member(&call.method),
        Node::NullSafeMethodCall(call) => member(&call.method),
        Node::StaticMethodCall(call) => member(&call.method),
        Node::PropertyAccess(access) => member(&access.property),
        Node::StaticPropertyAccess(access) => match &access.property {
            Variable::Direct(property) => Some(Named { name: property.name, place: property.span, whole }),
            _ => None,
        },
        Node::DirectVariable(variable) => at_the_start(variable.name),
        Node::ExitConstruct(_) | Node::DieConstruct(_) => at_the_start(b"exit"),
        Node::Echo(_) | Node::EchoTag(_) => at_the_start(b"echo"),
        Node::PrintConstruct(_) => at_the_start(b"print"),
        Node::ShellExecuteString(_) => at_the_start(b"shell_exec"),
        _ => None,
    }
}

fn class<'a>(expression: &Expression<'a>) -> Option<&'a [u8]> {
    match expression {
        Expression::Identifier(name) => name.value().rsplit(|byte| *byte == b'\\').next(),
        _ => None,
    }
}

fn text(source: &[u8], from: u32) -> (u32, u32) {
    let line = source[from as usize..].split(|byte| *byte == b'\n').next().unwrap_or_default();
    let indent = line.iter().take_while(|byte| byte.is_ascii_whitespace()).count() as u32;
    let width = line.trim_ascii_end().trim_suffix(b";").len() as u32;

    (from + indent, from + width.max(indent))
}
