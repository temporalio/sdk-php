use crate::language::Setting;
use mago_allocator::LocalArena;
use mago_database::file::File;
use mago_syntax::cst::{Access, Argument, ClassLikeMemberSelector, Expression, FunctionCall, Literal, LocalIdentifier, Node, Statement, Variable};
use mago_syntax::parser::parse_file;

#[derive(Default)]
pub struct Declared {
    pub classes: Vec<String>,
    pub functions: Vec<String>,
    pub constants: Vec<String>,
    pub removed: Vec<Option<String>>,
    pub shared: Vec<String>,
    pub aliases: Vec<(String, Option<String>)>,
    pub settings: Vec<Setting>,
}

pub fn declared(text: Vec<u8>) -> Declared {
    let arena = LocalArena::new();
    let file = File::ephemeral(b"".into(), text.into());
    let mut result = Declared::default();
    result.statements("", parse_file(&arena, &file).statements.as_slice());

    result
}

impl Declared {
    fn statements(&mut self, namespace: &str, statements: &[Statement]) {
        statements.iter().for_each(|statement| self.node(namespace, Node::Statement(statement)));
    }

    fn node(&mut self, namespace: &str, node: Node) {
        match node {
            Node::Namespace(inner) => {
                let name = inner.name.as_ref().map(|name| String::from_utf8_lossy(name.value()).into_owned()).unwrap_or_default();
                self.statements(&name, inner.statements().as_slice());
            }
            Node::Class(class) => self.class(namespace, &class.name, node),
            Node::Interface(class) => self.class(namespace, &class.name, node),
            Node::Trait(class) => self.class(namespace, &class.name, node),
            Node::Enum(class) => self.class(namespace, &class.name, node),
            Node::Function(function) => {
                self.functions.push(full(namespace, &function.name));
                self.statements(namespace, function.body.statements.as_slice());
            }
            Node::ConstantItem(item) => self.constants.push(full(namespace, &item.name)),
            Node::FunctionCall(call) => {
                self.constants.extend(defined(call));
                self.aliases.extend(aliased(call));
                self.settings.extend(written(call));
                node.visit_children(|child| self.node(namespace, child));
            }
            Node::StaticPropertyAccess(access) => {
                if let Variable::Direct(variable) = &access.property {
                    self.shared.push(String::from_utf8_lossy(variable.name).trim_start_matches('$').to_owned());
                }
                node.visit_children(|child| self.node(namespace, child));
            }
            Node::Unset(unset) => {
                self.removed.extend(unset.values.iter().filter_map(|value| removed(value)));
                node.visit_children(|child| self.node(namespace, child));
            }
            node => node.visit_children(|child| self.node(namespace, child)),
        }
    }

    fn class(&mut self, namespace: &str, name: &LocalIdentifier, node: Node) {
        self.classes.push(full(namespace, name));
        node.visit_children(|child| self.node(namespace, child));
    }
}

fn defined(call: &FunctionCall) -> Option<String> {
    calls(call, b"define").then(|| text(call, 0)).flatten()
}

fn aliased(call: &FunctionCall) -> Option<(String, Option<String>)> {
    calls(call, b"class_alias").then(|| Some((text(call, 1)?, text(call, 0)))).flatten()
}

fn calls(call: &FunctionCall, function: &[u8]) -> bool {
    let Expression::Identifier(name) = call.function else { return false };

    name.value().strip_prefix(b"\\").unwrap_or(name.value()).eq_ignore_ascii_case(function)
}

fn text(call: &FunctionCall, position: usize) -> Option<String> {
    let Expression::Literal(Literal::String(text)) = call.argument_list.arguments.get(position).map(Argument::value)? else { return None };

    Some(String::from_utf8_lossy(text.value.unwrap_or_default()).trim_start_matches('\\').to_owned())
}

fn written(call: &FunctionCall) -> Vec<Setting> {
    let Expression::Identifier(name) = call.function else { return vec![] };
    let name = String::from_utf8_lossy(name.value()).to_ascii_lowercase();
    let function = name.rsplit('\\').next().unwrap_or(&name);
    if !Setting::is_writer(function) {
        return vec![];
    }
    let setting = text(call, 0);

    Setting::ALL.into_iter().filter(|own| own.is_written(function, setting.as_deref())).collect()
}

fn removed(value: &Expression) -> Option<Option<String>> {
    let Expression::Access(Access::Property(access)) = value else { return None };

    Some(match &access.property {
        ClassLikeMemberSelector::Identifier(name) => Some(String::from_utf8_lossy(name.value).into_owned()),
        _ => None,
    })
}

fn full(namespace: &str, name: &LocalIdentifier) -> String {
    let name = String::from_utf8_lossy(name.value);

    if namespace.is_empty() { name.into_owned() } else { format!("{namespace}\\{name}") }
}
