use crate::context::ContextId;
use crate::graph::{FunctionId, Key, Site};
use std::rc::Rc;

const DEPTH: usize = 3;
const PATHS: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Source {
    Argument(FunctionId, u32),
    Step(Site),
    Input(ContextId, u32),
    Returned(ContextId),
    Raised(ContextId),
    Field(Site, Option<Key>),
    Outside,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Origin {
    pub source: Source,
    pub path: Vec<Key>,
    pub is_below: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Origins(Option<Rc<[Origin]>>);

impl From<Source> for Origin {
    fn from(source: Source) -> Self {
        Self { source, path: vec![], is_below: false }
    }
}

impl Origin {
    pub(crate) fn part(&self, key: Option<&Key>) -> Self {
        let mut part = self.clone();
        match key {
            Some(key) if !self.is_below && self.path.len() < DEPTH => part.path.push(key.clone()),
            _ => part.is_below = true,
        }

        part
    }

    fn covers(&self, other: &Self) -> bool {
        self.is_below && self.source == other.source && self.path.len() < other.path.len() && other.path.starts_with(&self.path)
    }

    pub(super) fn after(&self, start: &Self) -> Option<Self> {
        let is_after = self.path.starts_with(&start.path);
        let is_before = self.is_below && start.path.starts_with(&self.path);
        let path = if is_after { self.path[start.path.len()..].to_vec() } else { vec![] };

        (is_after || is_before).then(|| Self { path, is_below: self.is_below || start.is_below, ..self.clone() })
    }

    pub(super) fn with(&self, rest: &Self) -> Self {
        let mut whole = rest.path.iter().fold(self.clone(), |origin, key| origin.part(Some(key)));
        whole.is_below |= rest.is_below;

        whole
    }
}

impl Origins {
    pub fn iter(&self) -> impl Iterator<Item = &Origin> {
        self.0.iter().flat_map(|origins| origins.iter())
    }

    pub(super) fn has(&self, origin: &Origin) -> bool {
        let own = self.0.as_deref().unwrap_or_default();
        let starts = 0..=origin.path.len();
        let mut starts = starts.map(|length| (&origin.path[..length], length < origin.path.len() || origin.is_below));

        own.binary_search(origin).is_ok()
            || starts.any(|(path, is_covered)| {
                is_covered && own.binary_search_by(|own| (&own.source, own.path.as_slice(), own.is_below).cmp(&(&origin.source, path, true))).is_ok()
            })
    }

    pub fn part(&self, key: Option<&Key>) -> Self {
        self.iter().map(|origin| origin.part(key)).collect()
    }

    pub fn below(&self) -> Self {
        self.part(None)
    }

    pub fn join(&mut self, other: &Self) -> bool {
        let is_known = match (&self.0, &other.0) {
            (_, None) => true,
            (Some(own), Some(new)) => Rc::ptr_eq(own, new) || other.iter().all(|origin| self.has(origin)),
            (None, Some(_)) => false,
        };
        if !is_known {
            *self = if self.0.is_none() { other.clone() } else { self.iter().chain(other.iter()).cloned().collect() };
        }

        !is_known
    }
}

fn same_source(own: &Origin, other: &Origin) -> bool {
    own.source == other.source
}

fn shortened(origins: &[Origin]) -> Vec<Origin> {
    let whole = origins.iter().filter(|origin| origin.path.is_empty() && !origin.is_below).cloned();
    let below = Origin { is_below: true, ..Origin::from(origins[0].source.clone()) };

    whole.chain([below]).collect()
}

impl From<Origin> for Origins {
    fn from(origin: Origin) -> Self {
        Self(Some([origin].into()))
    }
}

impl From<Source> for Origins {
    fn from(source: Source) -> Self {
        Origin::from(source).into()
    }
}

impl FromIterator<Origin> for Origins {
    fn from_iter<T: IntoIterator<Item = Origin>>(origins: T) -> Self {
        let mut origins: Vec<_> = origins.into_iter().collect();
        origins.sort_unstable();
        origins.dedup_by(|next, own| next == own || own.covers(next));
        let is_crowded = |same: &[Origin]| same.len() > PATHS && same.iter().filter(|origin| !origin.path.is_empty()).count() > PATHS;
        if origins.chunk_by(same_source).any(is_crowded) {
            origins = origins.chunk_by(same_source).flat_map(|same| if is_crowded(same) { shortened(same) } else { same.to_vec() }).collect();
        }

        Self((!origins.is_empty()).then(|| origins.into()))
    }
}
