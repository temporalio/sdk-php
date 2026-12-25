use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::key::ArrayKey;
use mago_codex::ttype::atomic::generic::TGenericParameter;
use mago_codex::ttype::atomic::object::TObject;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::union::TUnion;
use mago_word::{Word, ascii_lowercase_word};

const DEEPEST_TEMPLATE: usize = 8;

pub fn atoms(kind: &TUnion) -> Vec<&TAtomic> {
    let mut atoms = vec![];
    collect(kind.types.iter(), 0, &mut atoms);
    atoms
}

fn collect<'t>(
    types: impl Iterator<Item = &'t TAtomic>,
    depth: usize,
    atoms: &mut Vec<&'t TAtomic>,
) {
    for atomic in types {
        match atomic {
            TAtomic::GenericParameter(parameter) if depth < DEEPEST_TEMPLATE => {
                collect(bounds(parameter).into_iter(), depth + 1, atoms);
            }
            atomic => atoms.push(atomic),
        }
    }
}

fn bounds(parameter: &TGenericParameter) -> Vec<&TAtomic> {
    let is_wide = parameter.constraint.types.iter().all(|atomic| {
        atomic.is_mixed()
            || matches!(
                atomic,
                TAtomic::Object(TObject::Any) | TAtomic::GenericParameter(_)
            )
    });
    let named =
        |part: &&TAtomic| matches!(part, TAtomic::Object(TObject::Named(_) | TObject::Enum(_)));
    let narrowed: Vec<_> = parameter
        .intersection_types
        .iter()
        .flatten()
        .filter(named)
        .collect();
    if is_wide && !narrowed.is_empty() {
        narrowed
    } else {
        parameter.get_bound_types().collect()
    }
}

pub fn is_closure(atomic: &TAtomic) -> bool {
    match atomic {
        TAtomic::Callable(callable) => callable.is_closure(),
        TAtomic::Object(TObject::Named(object)) => {
            object.name.as_bytes().eq_ignore_ascii_case(b"closure")
        }
        _ => false,
    }
}

pub fn literal_text(atomic: &TAtomic) -> Option<&[u8]> {
    match atomic {
        TAtomic::Scalar(TScalar::String(text)) => text.get_known_literal_value(),
        _ => None,
    }
}

pub fn literal_texts(kind: &TUnion) -> Option<Vec<Word>> {
    let texts = kind.types.iter().map(literal_text);
    texts.map(|text| text.map(ascii_lowercase_word)).collect()
}

pub fn pair(atomic: &TAtomic) -> Option<(&TUnion, &TUnion)> {
    let item = |index: usize| match atomic {
        TAtomic::Array(TArray::List(list)) => list
            .known_elements
            .as_ref()?
            .get(&index)
            .map(|(_, item)| item),
        TAtomic::Array(TArray::Keyed(array)) => array
            .known_items
            .as_ref()?
            .get(&ArrayKey::Integer(index as i64))
            .map(|(_, item)| item),
        _ => None,
    };
    item(2).is_none().then(|| item(0).zip(item(1)))?
}
