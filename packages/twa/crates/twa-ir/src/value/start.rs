use super::list::List;
use super::{Atom, Content, Kinds};
use crate::graph::Constant;

impl Content {
    pub fn text_after(first: &Self) -> Self {
        let is_text = first.classes.is_empty() && first.shape.is_none() && (first.kinds & !Kinds::TEXT).is_empty() && first.atoms.iter().all(is_text);

        Self { start: if is_text { first.common_start(&Self::default()) } else { List::default() }, ..Self::any_of(Kinds::TEXT) }
    }

    pub fn open_start(&self) -> &[u8] {
        &self.start
    }

    pub(super) fn common_start(&self, other: &Self) -> List<u8> {
        let contents = [self, other];
        let open = contents.into_iter().filter(|content| content.kinds.has(Kinds::TEXT)).map(Self::open_start);
        let fixed =
            contents.into_iter().flat_map(Self::constants).filter_map(|constant| if let Constant::Text(text) = constant { Some(&**text) } else { None });

        open.chain(fixed).reduce(shared).unwrap_or_default().to_vec().into()
    }
}

fn is_text(atom: &Atom) -> bool {
    matches!(atom, Atom::Constant(Constant::Text(_)))
}

fn shared<'t>(first: &'t [u8], second: &'t [u8]) -> &'t [u8] {
    let length = first.iter().zip(second).take_while(|(first, second)| first == second).count();

    &first[..length]
}
