use mago_syntax::cst::NodeKind;

const NO_PLACEHOLDER: &str = "a placeholder for one argument is not in PHP 8.4";
const SYNTAX_ERROR: &str = "the file has a syntax error";

pub const UNKNOWN: [(NodeKind, &str); 7] = [
    (NodeKind::DeclareColonDelimitedBody, "only ticks can have a body, and the call of a tick function is unknown"),
    (NodeKind::PlaceholderArgument, NO_PLACEHOLDER),
    (NodeKind::NamedPlaceholderArgument, NO_PLACEHOLDER),
    (NodeKind::Error, SYNTAX_ERROR),
    (NodeKind::MissingTerminator, SYNTAX_ERROR),
    (NodeKind::ClassLikeMemberMissingSelector, SYNTAX_ERROR),
    (NodeKind::ClassLikeConstantMissingSelector, SYNTAX_ERROR),
];
