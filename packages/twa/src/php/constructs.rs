use super::body::Body;
use super::callees::Callee;
use super::functions::name_of;
use mago_span::HasSpan;
use mago_syntax::cst::Node;

const BACKTICKS: &str = "backticks";

pub const CONSTRUCTS: [&str; 16] = [
    "echo",
    "print",
    "include",
    "include_once",
    "require",
    "require_once",
    BACKTICKS,
    "$_ENV",
    "$_SERVER",
    "$_GET",
    "$_POST",
    "$_COOKIE",
    "$_REQUEST",
    "$_SESSION",
    "$_FILES",
    "$GLOBALS",
];

impl<'arena> Body<'_, 'arena> {
    pub(super) fn construct(&mut self, node: Node<'arena, 'arena>) {
        let name = match node {
            Node::Echo(_) | Node::EchoTag(_) => "echo",
            Node::PrintConstruct(_) => "print",
            Node::ExitConstruct(_) => "exit",
            Node::DieConstruct(_) => "die",
            Node::IncludeConstruct(_) => "include",
            Node::IncludeOnceConstruct(_) => "include_once",
            Node::RequireConstruct(_) => "require",
            Node::RequireOnceConstruct(_) => "require_once",
            Node::ShellExecuteString(_) => BACKTICKS,
            Node::DirectVariable(variable) => {
                let mut names = CONSTRUCTS.into_iter();
                let Some(name) = names.find(|name| name.as_bytes() == variable.name) else {
                    return;
                };
                name
            }
            _ => return,
        };
        if let Some(function) = self.classes.functions.by_name(&name_of(name)) {
            let target = Callee::ForAnyClass(function).into();
            self.record(node.span(), |_| name.to_string(), target, vec![]);
        }
    }
}
