use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Int,
    String,
    Bool,
    Null,
    Array,
    Object,
    Throwable,
    Enum,
    Closure,
    Generator,
    Promise,
    Deferred,
    Scope,
    Activity,
    Child,
    External,
    Nexus,
    NexusHandle,
    ContinueAsNew,
    Logger,
    Opaque,
    Mixed,
    Never,
    Ambiguous,
}

impl fmt::Display for Kind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Int => "int",
            Self::String => "string",
            Self::Bool => "bool",
            Self::Null => "null",
            Self::Array => "array",
            Self::Object => "object",
            Self::Throwable => "throwable",
            Self::Enum => "enum",
            Self::Closure => "closure",
            Self::Generator => "generator",
            Self::Promise => "promise",
            Self::Deferred => "deferred",
            Self::Scope => "scope",
            Self::Activity => "activity stub",
            Self::Child => "child workflow stub",
            Self::External => "external workflow stub",
            Self::Nexus => "Nexus service stub",
            Self::NexusHandle => "Nexus operation handle",
            Self::ContinueAsNew => "continue as new stub",
            Self::Logger => "logger",
            Self::Opaque => "opaque",
            Self::Mixed => "mixed",
            Self::Never => "never",
            Self::Ambiguous => "ambiguous",
        })
    }
}
