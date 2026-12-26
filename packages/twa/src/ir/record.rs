use super::value::Value;
use serde::Deserialize;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Ir {
    pub functions: Vec<Function>,
    pub calls: Vec<Call>,
    pub stored: Vec<Stored>,
    pub errors: Vec<PackageError>,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Header {
    pub ir: u32,
    pub language: String,
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Record {
    Function(Function),
    Call(Call),
    Stored(Stored),
    Error(PackageError),
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Function {
    pub name: String,
    pub package: String,
    pub origin: Origin,
    pub file: Option<String>,
    #[serde(default)]
    pub line: u32,
    pub container: Option<u32>,
    #[serde(default)]
    pub parameters: Vec<Vec<String>>,
    pub interface: Option<String>,
    pub implementations: Option<Vec<u32>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    Own,
    Standard,
    Module,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Call {
    pub caller: u32,
    pub name: String,
    pub line: u32,
    pub text: Option<String>,
    pub target: Value,
    #[serde(default)]
    pub arguments: Vec<Argument>,
    #[serde(default)]
    pub ignored: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Argument {
    pub position: u32,
    #[serde(flatten)]
    pub value: Value,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stored {
    pub caller: u32,
    pub into: Place,
    #[serde(default)]
    pub position: u32,
    pub package: Option<String>,
    pub line: u32,
    pub text: Option<String>,
    pub value: Value,
    #[serde(default)]
    pub ignored: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    Field,
    Element,
    Channel,
    Result,
    Interface,
    Value,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageError {
    pub package: String,
    pub file: Option<String>,
    pub line: Option<u32>,
    pub text: String,
}

impl Record {
    pub fn last_function(&self) -> Option<u32> {
        match self {
            Self::Function(function) => {
                let implementations = function.implementations.iter().flatten().copied();
                implementations.chain(function.container).max()
            }
            Self::Call(call) => {
                let values = call.arguments.iter().map(|argument| &argument.value);
                let named = values.chain([&call.target]).flat_map(Value::named);
                named.chain([call.caller]).max()
            }
            Self::Stored(stored) => stored.value.named().chain([stored.caller]).max(),
            Self::Error(_) => None,
        }
    }
}
