use super::arguments::{Arguments, argument, missing};
use super::body::Found;
use super::file::Scan;
use super::rule::Rule;
use crate::php::RANDOM;
use mago_syntax::cst;

pub(super) const RULE: Rule = Rule { reason: RANDOM, static_method: Some(static_method), instance: Some(instance), ..Rule::NONE };

const RANDOMIZER_METHODS: [&str; 9] =
    ["getint", "getbytes", "getbytesfromstring", "getfloat", "nextfloat", "nextint", "pickarraykeys", "shufflearray", "shufflebytes"];

fn static_method(_scan: &Scan, _found: &Found, class: &str, method: &str, _list: Option<Arguments>) -> bool {
    GENERATORS.iter().any(|(owner, methods)| *owner == class && methods.contains(&method)) || (IDS.contains(&class) && method == "generate")
}

fn instance(scan: &Scan, _found: &Found, class: &str, list: Option<Arguments>) -> bool {
    match class {
        "random\\engine\\mt19937" | "random\\engine\\pcgoneseq128xslrr64" | "random\\engine\\xoshiro256starstar" => missing(scan, list, 0, b"seed"),
        _ => IDS.contains(&class) && missing(scan, list, 0, b"uid"),
    }
}

pub(super) fn uses_default_engine(scan: &Scan, object: &cst::Expression, method: &str) -> bool {
    RANDOMIZER_METHODS.contains(&method.to_ascii_lowercase().as_str()) && scan.default_randomizer(object)
}

pub(super) const IDS: &[&str] = &[
    "symfony\\component\\uid\\ulid",
    "symfony\\component\\uid\\uuidv1",
    "symfony\\component\\uid\\uuidv4",
    "symfony\\component\\uid\\uuidv6",
    "symfony\\component\\uid\\uuidv7",
];

pub(super) const GENERATORS: &[(&str, &[&str])] = &[
    ("illuminate\\support\\str", &["uuid", "uuid7", "ordereduuid", "ulid", "random", "password"]),
    ("ramsey\\uuid\\uuid", &["uuid1", "uuid2", "uuid4", "uuid6", "uuid7"]),
    ("symfony\\component\\uid\\uuid", &["v1", "v4", "v6", "v7"]),
    ("robinvdvleuten\\ulid\\ulid", &["generate", "fromtimestamp"]),
    ("ulid\\ulid", &["generate", "fromtimestamp"]),
    ("rhumsaa\\uuid\\uuid", &["uuid1", "uuid4"]),
    ("cake\\utility\\text", &["uuid"]),
    ("nette\\utils\\random", &["generate"]),
];
impl<'a> Scan<'a> {
    pub(super) fn default_randomizer(&self, value: &cst::Expression) -> bool {
        matches!(value.unparenthesized(), cst::Expression::Instantiation(item)
            if self.class_receiver(item.class).is_some_and(|(_,class)| class.eq_ignore_ascii_case("Random\\Randomizer"))
                && matches!(argument(item.argument_list.as_ref().map(|list| Arguments::List(list.arguments.as_slice())),0,b"engine"), None | Some(cst::Expression::Literal(cst::Literal::Null(_)))))
    }
}
