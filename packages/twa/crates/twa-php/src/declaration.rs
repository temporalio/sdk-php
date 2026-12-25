use std::fmt;
use std::rc::Rc;
use twa_ir::graph::{FunctionId, Line, Name};

#[derive(Clone, Debug, PartialEq)]
pub enum Type {
    Class(Name),
    Null,
    Bool,
    True,
    False,
    Int,
    Float,
    Text,
    Array,
    Callable,
    Iterable,
    Object,
    Mixed,
    Void,
    Never,
    Late,
    Scope,
    Parent,
    Nullable(Box<Type>),
    Union(Vec<Type>),
    Intersection(Vec<Type>),
}

#[derive(Clone, Debug)]
pub struct Parameter {
    pub name: Name,
    pub hint: Option<Type>,
    pub is_optional: bool,
    pub variadic: bool,
    pub by_reference: bool,
    pub promoted: Option<Flags>,
    pub hooks: Vec<FunctionId>,
    pub is_virtual: bool,
    pub attributes: Vec<Attribute>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Visibility {
    #[default]
    Public,
    Protected,
    Private,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Flags {
    pub visibility: Visibility,
    pub write_visibility: Option<Visibility>,
    pub has_visibility: bool,
    pub is_static: bool,
    pub is_final: bool,
    pub is_abstract: bool,
    pub is_readonly: bool,
}

#[derive(Clone, Debug)]
pub struct Attribute {
    pub name: Name,
    pub line: Line,
    pub arguments: Vec<(Option<Name>, FunctionId)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Main,
    Function,
    Method,
    Closure,
    Arrow,
    Value,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClassKind {
    Class,
    Interface,
    Trait,
    Enum,
}

#[derive(Clone, Debug)]
pub struct ConstantDeclaration {
    pub name: Name,
    pub flags: Flags,
    pub hint: Option<Type>,
    pub value: Option<FunctionId>,
    pub is_case: bool,
    pub attributes: Vec<Attribute>,
}

#[derive(Clone, Debug)]
pub struct PropertyDeclaration {
    pub name: Name,
    pub flags: Flags,
    pub hint: Option<Type>,
    pub default: Option<FunctionId>,
    pub hooks: Vec<FunctionId>,
    pub is_promoted: bool,
    pub is_virtual: bool,
    pub attributes: Vec<Attribute>,
}

#[derive(Clone, Debug)]
pub struct Alias {
    pub class: Option<Name>,
    pub method: Name,
    pub alias: Option<Name>,
    pub flags: Option<Flags>,
}

#[derive(Clone, Debug)]
pub struct Precedence {
    pub class: Name,
    pub method: Name,
    pub excluded: Vec<Name>,
}

#[derive(Clone, Debug)]
pub struct ClassDeclaration {
    pub name: Name,
    pub kind: ClassKind,
    pub flags: Flags,
    pub path: Name,
    pub line: Line,
    pub is_anonymous: bool,
    pub parent: Option<Name>,
    pub interfaces: Vec<Name>,
    pub traits: Vec<Name>,
    pub aliases: Vec<Alias>,
    pub precedences: Vec<Precedence>,
    pub backing: Option<Type>,
    pub constants: Vec<ConstantDeclaration>,
    pub properties: Vec<PropertyDeclaration>,
    pub methods: Vec<FunctionId>,
    pub attributes: Vec<Attribute>,
}

#[derive(Clone, Debug)]
pub struct Signature {
    pub shape: Shape,
    pub path: Name,
    pub line: Line,
    pub end_line: Line,
    pub flags: Flags,
    pub is_strict: bool,
    pub has_object: bool,
    pub returns_reference: bool,
    pub parameters: Vec<Parameter>,
    pub result: Option<Type>,
    pub attributes: Vec<Attribute>,
}

#[derive(Clone, Debug)]
pub enum Declaration {
    Function(FunctionId),
    EarlyClass(Rc<ClassDeclaration>),
    Class(Rc<ClassDeclaration>),
    Constant(Name),
}

impl fmt::Display for Declaration {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Function(function) => write!(formatter, "function {function}"),
            Self::EarlyClass(class) => write!(formatter, "early class {}", class.name),
            Self::Class(class) => write!(formatter, "class {}", class.name),
            Self::Constant(name) => write!(formatter, "constant {name}"),
        }
    }
}
