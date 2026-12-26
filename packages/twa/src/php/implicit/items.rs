use crate::php::types::atoms;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::union::TUnion;

pub fn items(atomic: &TAtomic) -> Vec<&TAtomic> {
    let TAtomic::Array(array) = atomic else {
        return vec![atomic];
    };
    let kinds: Vec<&TUnion> = match array {
        TArray::List(list) => {
            let known = list.known_elements.iter().flat_map(|items| items.values());
            let known = known.map(|(_, kind)| kind);
            known.chain([&*list.element_type]).collect()
        }
        TArray::Keyed(array) => {
            let known = array.known_items.iter().flat_map(|items| items.values());
            let known = known.map(|(_, kind)| kind);
            let general = array.parameters.iter().map(|(_, kind)| &**kind);
            known.chain(general).collect()
        }
    };
    let items = kinds.into_iter().flat_map(atoms).flat_map(items);
    items.filter(|atomic| !atomic.is_never()).collect()
}
