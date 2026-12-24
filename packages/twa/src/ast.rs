use std::fmt;
use std::ops::Range;
use std::rc::Rc;

#[derive(Clone)]
pub struct At {
    pub file: Rc<str>,
    pub line: u32,
    pub span: Range<u32>,
}

impl fmt::Debug for At {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("At")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operator {
    Add,
    Subtract,
    Multiply,
    Divide,
    Modulo,
    Power,
    BitAnd,
    BitOr,
    BitXor,
    ShiftLeft,
    ShiftRight,
    Spaceship,
    InstanceOf,
    Xor,
    Concat,
    Coalesce,
    Equal,
    NotEqual,
    Identical,
    NotIdentical,
    Less,
    LessOrEqual,
    Greater,
    GreaterOrEqual,
    And,
    Or,
}

#[derive(Clone, Debug)]
pub struct Expr {
    pub at: At,
    pub node: Node,
}

#[derive(Clone, Debug)]
pub enum Part {
    Text(String),
    Value(Expr),
}

#[derive(Clone, Debug)]
pub struct Item {
    pub key: Option<Expr>,
    pub value: Expr,
}

#[derive(Clone, Debug)]
pub struct Argument {
    pub name: Option<String>,
    pub value: Expr,
}

#[derive(Clone, Debug)]
pub struct Arm {
    pub conditions: Vec<Expr>,
    pub body: Expr,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cast {
    Bool,
    Int,
    Float,
    String,
    Array,
    Object,
}

#[derive(Clone, Debug)]
pub enum Node {
    Null,
    Bool(bool),
    Int(i64),
    Float(String),
    String(String),
    Interpolated(Vec<Part>),
    ClassConstant { class: String, name: String },
    ClassOf(Box<Expr>),
    Clone(Box<Expr>),
    Array(Vec<Option<Item>>),
    Variable(String),
    Assign(Box<Expr>, Box<Expr>),
    Compound(Operator, Box<Expr>, Box<Expr>),
    Increment { target: Box<Expr>, step: i64, prefix: bool },
    Property { owner: Box<Expr>, name: String, nullsafe: bool },
    Index { array: Box<Expr>, key: Option<Box<Expr>> },
    Yield(Option<Box<Expr>>),
    YieldFrom(Box<Expr>),
    Binary(Operator, Box<Expr>, Box<Expr>),
    Negate(Box<Expr>),
    Not(Box<Expr>),
    Cast(Cast, Box<Expr>),
    Empty(Box<Expr>),
    Isset(Vec<Expr>),
    InstanceOf(Box<Expr>, String),
    Ternary { condition: Box<Expr>, then: Box<Expr>, otherwise: Box<Expr> },
    Match { subject: Box<Expr>, arms: Vec<Arm>, default: Option<Box<Expr>> },
    Throw(Box<Expr>),
    Closure(Rc<Function>),
    New { class: String, arguments: Vec<Argument> },
    Method { owner: Box<Expr>, name: String, arguments: Vec<Argument> },
    MethodReference { owner: Box<Expr>, name: String },
    StaticMethod { class: String, name: String, arguments: Vec<Argument> },
    StaticProperty { class: String, name: String },
    StaticVariable(String),
    Function { name: String, fallback: Option<Box<str>>, arguments: Vec<Argument> },
    Invoke { callee: Box<Expr>, arguments: Vec<Argument> },
    Unpack(Box<Expr>),
    Reference { variable: Box<Expr>, method: String, parameter: String },
    Unknown(&'static str),
    Exit,
    Unsupported(&'static str),
}

#[derive(Clone, Debug)]
pub struct Statement {
    pub at: At,
    pub kind: Kind,
}

#[derive(Clone, Debug)]
pub struct Catch {
    pub at: At,
    pub classes: Vec<String>,
    pub variable: Option<String>,
    pub body: Vec<Statement>,
}

#[derive(Clone, Debug)]
pub struct Case {
    pub at: At,
    pub condition: Option<Expr>,
    pub body: Vec<Statement>,
}

#[derive(Clone, Debug)]
pub enum Kind {
    Expression(Expr),
    Return(Option<Expr>),
    If { clauses: Vec<(Expr, Vec<Statement>)>, otherwise: Vec<Statement> },
    For { init: Vec<Expr>, conditions: Vec<Expr>, advance: Vec<Expr>, body: Vec<Statement> },
    DoWhile { body: Vec<Statement>, condition: Expr },
    Foreach { array: Expr, key: Option<Expr>, value: Box<Expr>, body: Vec<Statement> },
    Break(usize),
    Continue(usize),
    Try { body: Vec<Statement>, catches: Vec<Catch>, finally: Option<Rc<Vec<Statement>>> },
    Switch { subject: Expr, cases: Vec<Case> },
    Unset(Vec<Expr>),
    Block(Vec<Statement>),
    Label(String),
    Goto(String),
    Nothing,
    Unsupported(&'static str),
}

#[derive(Clone, Debug)]
pub enum Hint {
    Name(String),
    Nullable(Box<Hint>),
    Union(Vec<Hint>),
    Object,
    Generic(String, Vec<Hint>),
    Shape(Vec<(String, Hint)>),
    Other,
}

#[derive(Clone, Debug)]
pub struct Parameter {
    pub at: At,
    pub name: String,
    pub hint: Option<Hint>,
    pub default: Option<Expr>,
    pub variadic: bool,
    pub by_reference: bool,
    pub promoted: bool,
    pub element_of: Option<Rc<Expr>>,
}

#[derive(Clone, Debug)]
pub struct Use {
    pub name: String,
    pub by_reference: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Method,
    Closure,
    Arrow,
}

#[derive(Clone, Debug)]
pub struct Attribute {
    pub name: String,
    pub arguments: Vec<Argument>,
}

#[derive(Clone, Debug)]
pub struct Function {
    pub at: At,
    pub shape: Shape,
    pub name: String,
    pub attributes: Vec<Attribute>,
    pub parameters: Vec<Parameter>,
    pub uses: Vec<Use>,
    pub result: Option<Hint>,
    pub doc_result: Option<Hint>,
    pub templates: Vec<(String, String)>,
    pub reference: Option<Box<Expr>>,
    pub body: Vec<Statement>,
    pub is_abstract: bool,
    pub is_static: bool,
    pub is_public: bool,
    pub is_private: bool,
    pub pairs: Option<Rc<Function>>,
}

#[derive(Clone, Debug)]
pub struct Property {
    pub at: At,
    pub name: String,
    pub scope: String,
    pub attributes: Vec<Attribute>,
    pub hint: Option<Hint>,
    pub doc: Option<Hint>,
    pub default: Option<Expr>,
    pub is_public: bool,
    pub is_private: bool,
    pub is_static: bool,
    pub is_readonly: bool,
    pub is_hooked: bool,
    pub has_hook_body: bool,
}

#[derive(Clone, Debug)]
pub struct Constant {
    pub name: String,
    pub hint: Option<Hint>,
    pub value: Option<Expr>,
    pub is_case: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClassKind {
    Class,
    Interface,
    Enum,
    Trait,
}

#[derive(Clone, Debug)]
pub struct Alias {
    pub source: Option<String>,
    pub method: String,
    pub name: String,
    pub visibility: Option<Visibility>,
}

#[derive(Clone, Copy, Debug)]
pub struct Visibility {
    pub is_public: bool,
    pub is_private: bool,
}

#[derive(Debug)]
pub struct Class {
    pub name: String,
    pub file: Rc<str>,
    pub line: u32,
    pub kind: ClassKind,
    pub attributes: Vec<Attribute>,
    pub parents: Vec<String>,
    pub methods: Vec<Rc<Function>>,
    pub properties: Vec<Property>,
    pub constants: Vec<Constant>,
    pub doc_methods: Vec<(String, Hint)>,
    pub aliases: Vec<Alias>,
    pub is_abstract: bool,
    pub is_final: bool,
    pub is_readonly: bool,
    pub invalid: Option<At>,
}

impl Function {
    pub fn refers(&self, name: &str) -> bool {
        self.uses.iter().any(|item| item.name == name && item.by_reference)
    }

    pub fn shared(&self) -> Vec<&str> {
        let mut names = vec![];
        for statement in &self.body {
            statement.walk(&mut |statement| {
                for expression in statement.expressions() {
                    expression.walk(&mut |part| {
                        if let Node::Closure(inner) = &part.node {
                            names.extend(inner.uses.iter().filter(|item| item.by_reference).map(|item| item.name.as_str()));
                        }
                    });
                }
            });
        }
        names.sort_unstable();
        names.dedup();

        names
    }

    pub fn is_generator(&self) -> bool {
        self.body.iter().any(|statement| statement.any(&mut |node| matches!(node, Node::Yield(_) | Node::YieldFrom(_))))
    }
}

impl Expr {
    pub fn children(&self) -> Vec<&Expr> {
        fn values(arguments: &[Argument]) -> Vec<&Expr> {
            arguments.iter().map(|argument| &argument.value).collect()
        }

        match &self.node {
            Node::Interpolated(parts) => parts
                .iter()
                .filter_map(|part| match part {
                    Part::Value(value) => Some(value),
                    Part::Text(_) => None,
                })
                .collect(),
            Node::Array(items) => items.iter().flatten().flat_map(|item| item.key.iter().chain(std::iter::once(&item.value))).collect(),
            Node::Assign(left, right) | Node::Compound(_, left, right) | Node::Binary(_, left, right) => vec![left, right],
            Node::Index { array, key } => std::iter::once(&**array).chain(key.as_deref()).collect(),
            Node::Yield(value) => value.iter().map(|value| &**value).collect(),
            Node::ClassOf(value)
            | Node::Clone(value)
            | Node::YieldFrom(value)
            | Node::Negate(value)
            | Node::Not(value)
            | Node::Cast(_, value)
            | Node::Empty(value)
            | Node::InstanceOf(value, _)
            | Node::Throw(value)
            | Node::Increment { target: value, .. }
            | Node::Property { owner: value, .. }
            | Node::Unpack(value)
            | Node::Reference { variable: value, .. }
            | Node::MethodReference { owner: value, .. } => vec![value],
            Node::Isset(items) => items.iter().collect(),
            Node::Ternary { condition, then, otherwise } => vec![condition, then, otherwise],
            Node::Match { subject, arms, default } => std::iter::once(&**subject)
                .chain(arms.iter().flat_map(|arm| arm.conditions.iter().chain(std::iter::once(&arm.body))))
                .chain(default.as_deref())
                .collect(),
            Node::New { arguments, .. } | Node::StaticMethod { arguments, .. } | Node::Function { arguments, .. } => values(arguments),
            Node::Method { owner: first, arguments, .. } | Node::Invoke { callee: first, arguments } => {
                std::iter::once(&**first).chain(values(arguments)).collect()
            }
            Node::Null
            | Node::Bool(_)
            | Node::Int(_)
            | Node::Float(_)
            | Node::String(_)
            | Node::ClassConstant { .. }
            | Node::Variable(_)
            | Node::StaticProperty { .. }
            | Node::StaticVariable(_)
            | Node::Closure(_)
            | Node::Unknown(_)
            | Node::Exit
            | Node::Unsupported(_) => vec![],
        }
    }

    pub fn any(&self, filter: &mut dyn FnMut(&Node) -> bool) -> bool {
        filter(&self.node) || self.children().into_iter().any(|child| child.any(filter))
    }

    pub fn walk<'a>(&'a self, visit: &mut dyn FnMut(&'a Expr)) {
        visit(self);
        for child in self.children() {
            child.walk(visit);
        }
    }
}

impl Statement {
    pub fn expressions(&self) -> Vec<&Expr> {
        match &self.kind {
            Kind::Expression(value) => vec![value],
            Kind::Return(value) => value.iter().collect(),
            Kind::If { clauses, .. } => clauses.iter().map(|(condition, _)| condition).collect(),
            Kind::For { init, conditions, advance, .. } => init.iter().chain(conditions).chain(advance).collect(),
            Kind::Foreach { array, .. } => vec![array],
            Kind::DoWhile { condition, .. } => vec![condition],
            Kind::Switch { subject, cases } => std::iter::once(subject).chain(cases.iter().filter_map(|case| case.condition.as_ref())).collect(),
            Kind::Unset(values) => values.iter().collect(),
            _ => vec![],
        }
    }

    pub fn bodies(&self) -> Vec<&[Statement]> {
        match &self.kind {
            Kind::If { clauses, otherwise } => clauses.iter().map(|(_, body)| &body[..]).chain(std::iter::once(&otherwise[..])).collect(),
            Kind::For { body, .. } | Kind::Foreach { body, .. } | Kind::DoWhile { body, .. } | Kind::Block(body) => vec![body],
            Kind::Try { body, catches, finally } => {
                std::iter::once(&body[..]).chain(catches.iter().map(|catch| &catch.body[..])).chain(finally.iter().map(|finally| &finally[..])).collect()
            }
            Kind::Switch { cases, .. } => cases.iter().map(|case| &case.body[..]).collect(),
            _ => vec![],
        }
    }

    pub fn any(&self, filter: &mut dyn FnMut(&Node) -> bool) -> bool {
        self.expressions().into_iter().any(|expression| expression.any(filter))
            || self.bodies().into_iter().any(|body| body.iter().any(|statement| statement.any(filter)))
    }

    pub fn walk<'a>(&'a self, visit: &mut dyn FnMut(&'a Statement)) {
        visit(self);
        for body in self.bodies() {
            for statement in body {
                statement.walk(visit);
            }
        }
    }
}
