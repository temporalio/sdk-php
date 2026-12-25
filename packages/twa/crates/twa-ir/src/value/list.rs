use std::ops::Deref;
use std::rc::Rc;

#[derive(Debug)]
pub(super) struct List<T>(Option<Rc<[T]>>);

impl<T> List<T> {
    pub fn is_same(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Some(own), Some(new)) => Rc::ptr_eq(own, new),
            (None, None) => true,
            _ => false,
        }
    }
}

impl<T> Default for List<T> {
    fn default() -> Self {
        Self(None)
    }
}

impl<T> Clone for List<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T: PartialEq> PartialEq for List<T> {
    fn eq(&self, other: &Self) -> bool {
        self.is_same(other) || self[..] == other[..]
    }
}

impl<T: Eq> Eq for List<T> {}

impl<T> Deref for List<T> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        self.0.as_deref().unwrap_or_default()
    }
}

impl<T> From<Vec<T>> for List<T> {
    fn from(items: Vec<T>) -> Self {
        Self((!items.is_empty()).then(|| items.into()))
    }
}

impl<T, const COUNT: usize> From<[T; COUNT]> for List<T> {
    fn from(items: [T; COUNT]) -> Self {
        Self((COUNT > 0).then(|| items.into()))
    }
}
