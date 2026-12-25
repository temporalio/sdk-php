use super::super::{Unit, name};
use super::hint::is_reserved;
use mago_syntax::cst::{Constant, Declare, DeclareBody, InlineKind, Namespace, NamespaceBody, Node, Statement, Use, UseItem, UseItems, UseType};
use std::collections::{HashMap, HashSet};
use twa_ir::graph::{Line, Name};

const KEYWORDS: [&str; 71] = [
    "__halt_compiler",
    "abstract",
    "and",
    "array",
    "as",
    "break",
    "callable",
    "case",
    "catch",
    "class",
    "clone",
    "const",
    "continue",
    "declare",
    "default",
    "do",
    "echo",
    "else",
    "elseif",
    "empty",
    "enddeclare",
    "endfor",
    "endforeach",
    "endif",
    "endswitch",
    "endwhile",
    "eval",
    "extends",
    "final",
    "finally",
    "fn",
    "for",
    "foreach",
    "function",
    "global",
    "goto",
    "if",
    "implements",
    "include",
    "include_once",
    "instanceof",
    "insteadof",
    "interface",
    "isset",
    "list",
    "match",
    "namespace",
    "new",
    "or",
    "print",
    "private",
    "protected",
    "public",
    "require",
    "require_once",
    "return",
    "static",
    "switch",
    "throw",
    "trait",
    "try",
    "unset",
    "use",
    "var",
    "while",
    "xor",
    "yield",
    "__class__",
    "__line__",
    "__file__",
    "__function__",
];

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Symbol {
    Class,
    Function,
    Constant,
}

#[derive(Default)]
pub struct Symbols {
    imports: HashMap<(Symbol, String), Name>,
    seen: HashSet<(Symbol, String)>,
    has_braces: bool,
    is_nested: bool,
}

impl Symbol {
    fn of(kind: Option<&UseType>) -> Self {
        match kind {
            None => Self::Class,
            Some(UseType::Function(_)) => Self::Function,
            Some(UseType::Const(_)) => Self::Constant,
        }
    }

    fn word(self) -> &'static str {
        match self {
            Self::Class => "",
            Self::Function => " function",
            Self::Constant => " const",
        }
    }

    fn key(self, name: &str) -> (Self, String) {
        (self, if self == Self::Constant { name.into() } else { name.to_ascii_lowercase() })
    }
}

impl Unit<'_> {
    pub fn check_symbols(&self, statements: &[Statement]) {
        let is_first = |position: usize| statements[..position].iter().all(can_precede_strict_types);
        for (position, statement) in statements.iter().enumerate() {
            if let Statement::Declare(declare) = statement {
                self.check_declare(declare, is_first(position));
            }
            self.walk(Node::Statement(statement), false);
        }
    }

    fn check_declare(&self, declare: &Declare, is_first: bool) {
        let line = self.line(declare);
        for item in declare.items.iter() {
            if !item.name.value.eq_ignore_ascii_case(b"strict_types") {
                continue;
            }
            if !is_first {
                self.fatal(line, "strict_types declaration must be the very first statement in the script");
            }
            if !matches!(declare.body, DeclareBody::Statement(Statement::Noop(_))) {
                self.fatal(line, "strict_types declaration must not use block mode");
            }
        }
    }

    fn walk(&self, node: Node, is_in_class: bool) {
        match node {
            Node::Namespace(namespace) => return self.walk_namespace(namespace),
            Node::Use(item) => self.walk_use(item),
            Node::Constant(constant) => self.walk_constant(constant),
            Node::Function(function) => self.declare_symbol(Symbol::Function, function.name.value, self.line(function)),
            Node::Class(class) => self.walk_class(class.name.value, "a class", self.line(class), is_in_class),
            Node::Interface(class) => self.walk_class(class.name.value, "an interface", self.line(class), is_in_class),
            Node::Trait(class) => self.walk_class(class.name.value, "a trait", self.line(class), is_in_class),
            Node::Enum(class) => self.walk_class(class.name.value, "an enum", self.line(class), is_in_class),
            _ => {}
        }
        let is_class = matches!(node, Node::Class(_) | Node::Interface(_) | Node::Trait(_) | Node::Enum(_) | Node::AnonymousClass(_));
        node.visit_children(|child| self.walk(child, is_in_class || is_class));
    }

    fn walk_namespace(&self, namespace: &Namespace) {
        let line = self.line(namespace);
        let written = namespace.name.as_ref().map(|identifier| name(identifier.value()));
        let has_braces = matches!(namespace.body, NamespaceBody::BraceDelimited(_));
        if self.symbols.borrow().is_nested {
            self.fatal(line, "Namespace declarations cannot be nested");
        }
        if self.symbols.borrow().has_braces && !has_braces {
            self.fatal(line, "Cannot mix bracketed namespace declarations with unbracketed namespace declarations");
        }
        if let Some(written) = written.as_ref().filter(|written| written.eq_ignore_ascii_case("namespace")) {
            self.fatal(line, format!("Cannot use '{written}' as namespace name"));
        }
        if written.as_ref().is_some_and(|written| written.to_ascii_lowercase().starts_with("namespace\\")) {
            self.unknown(line, "PHP does not accept a namespace name that starts with namespace");
        }
        let outer = std::mem::replace(&mut *self.namespace.borrow_mut(), written.unwrap_or_else(|| "".into()));
        {
            let mut symbols = self.symbols.borrow_mut();
            symbols.imports.clear();
            symbols.seen.clear();
            symbols.has_braces |= has_braces;
            symbols.is_nested = has_braces;
        }
        Node::Namespace(namespace).visit_children(|child| self.walk(child, false));
        self.symbols.borrow_mut().is_nested = false;
        *self.namespace.borrow_mut() = outer;
        let statements = match &namespace.body {
            NamespaceBody::Implicit(body) => body.statements.as_slice(),
            NamespaceBody::BraceDelimited(block) => block.statements.as_slice(),
        };
        for statement in statements {
            if let Statement::Declare(declare) = statement {
                self.check_declare(declare, false);
            }
        }
    }

    fn walk_use(&self, statement: &Use) {
        let of = |prefix: &str, kind: Option<&UseType>, item: &UseItem| self.import(Symbol::of(kind), prefix, item);
        match &statement.items {
            UseItems::Sequence(list) => list.items.iter().for_each(|item| of("", None, item)),
            UseItems::TypedSequence(list) => list.items.iter().for_each(|item| of("", Some(&list.r#type), item)),
            UseItems::MixedList(list) if list.items.is_empty() => self.unknown(self.line(statement), "PHP does not accept an empty group"),
            UseItems::TypedList(list) => {
                let prefix = format!("{}\\", name(list.namespace.value()));
                list.items.iter().for_each(|item| of(&prefix, Some(&list.r#type), item));
            }
            UseItems::MixedList(list) => {
                let prefix = format!("{}\\", name(list.namespace.value()));
                list.items.iter().for_each(|item| of(&prefix, item.r#type.as_ref(), &item.item));
            }
        }
    }

    fn import(&self, kind: Symbol, prefix: &str, item: &UseItem) {
        let line = self.line(item);
        let bare = name(item.name.value());
        if !prefix.is_empty() && bare.starts_with('\\') {
            self.unknown(line, "PHP does not accept a full name in a group");
        }
        let old: Name = format!("{prefix}{}", bare.strip_prefix('\\').unwrap_or(&bare)).into();
        let new = item.alias.as_ref().map(|alias| name(alias.identifier.value));
        let new: Name = new.unwrap_or_else(|| old.rsplit('\\').next().unwrap_or(&old).into());
        if kind == Symbol::Class && is_reserved(&new) {
            return self.fatal(line, format!("Cannot use {old} as {new} because '{new}' is a special class name"));
        }
        if item.alias.is_none() && !old.contains('\\') && self.namespace.borrow().is_empty() {
            self.notice(line, "Warning", format!("The use statement with non-compound name '{new}' has no effect"));
        }
        let full = kind.key(&self.prefixed(&new));
        let is_seen = self.symbols.borrow().seen.contains(&full) && !old.eq_ignore_ascii_case(&full.1);
        let is_known = self.symbols.borrow_mut().imports.insert(kind.key(&new), old.clone()).is_some();
        if is_seen || is_known {
            self.fatal(line, format!("Cannot use{} {old} as {new} because the name is already in use", kind.word()));
        }
    }

    fn prefixed(&self, bare: &str) -> Name {
        let namespace = self.namespace.borrow();

        if namespace.is_empty() { bare.into() } else { format!("{namespace}\\{bare}").into() }
    }

    fn walk_constant(&self, constant: &Constant) {
        for item in constant.items.iter() {
            let line = self.line(item);
            let bare = name(item.name.value);
            if matches!(&*bare.to_ascii_lowercase(), "true" | "false" | "null") {
                self.fatal(line, format!("Cannot redeclare constant '{bare}'"));
            }
            if matches!(&*bare.to_ascii_lowercase(), "exit" | "die") {
                self.unknown(line, "PHP does not accept exit as a name");
            }
            self.declare_symbol(Symbol::Constant, item.name.value, line);
        }
    }

    fn walk_class(&self, written: &[u8], kind: &str, line: Line, is_in_class: bool) {
        if is_in_class {
            self.fatal(line, "Class declarations may not be nested");
        }
        if written == b"_" {
            self.notice(line, "Deprecated", format!("Using \"_\" as {kind} name is deprecated since 8.4"));
        }
        self.declare_symbol(Symbol::Class, written, line);
    }

    fn declare_symbol(&self, kind: Symbol, written: &[u8], line: Line) {
        let bare = name(written);
        if KEYWORDS.contains(&&*bare.to_ascii_lowercase()) {
            self.unknown(line, "PHP does not accept a keyword as a name");
        }
        let full = self.prefixed(&bare);
        let key = kind.key(&full);
        let import = self.symbols.borrow().imports.get(&kind.key(&bare)).cloned();
        let is_other = import.is_some_and(|import| if kind == Symbol::Constant { import != full } else { !import.eq_ignore_ascii_case(&full) });
        match kind {
            Symbol::Class if is_other => self.fatal(line, format!("Cannot redeclare class {full} (previously declared as local import)")),
            Symbol::Function if is_other => self.fatal(line, format!("Cannot redeclare function {full}() (previously declared as local import)")),
            Symbol::Constant if is_other => self.fatal(line, format!("Cannot declare const {full} because the name is already in use")),
            Symbol::Function if matches!(&*bare.to_ascii_lowercase(), "exit" | "die") => self.unknown(line, "PHP does not accept exit as a name"),
            Symbol::Function if bare.eq_ignore_ascii_case("assert") => {
                self.fatal(line, "Defining a custom assert() function is not allowed, as the function has special semantics");
            }
            Symbol::Class | Symbol::Function | Symbol::Constant => {}
        }
        self.symbols.borrow_mut().seen.insert(key);
    }
}

fn can_precede_strict_types(statement: &Statement) -> bool {
    match statement {
        Statement::Inline(inline) => inline.kind == InlineKind::Shebang,
        statement => matches!(statement, Statement::OpeningTag(_) | Statement::Declare(_)),
    }
}
