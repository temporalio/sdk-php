use super::body::Body;
use super::date_format::is_complete;
use super::date_text::is_absolute;
use super::types::{atoms, literal_text};
use super::written::Content;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::union::TUnion;

const MOMENT: &[u8] = b"DateTimeInterface";

impl Body<'_, '_> {
    pub(super) fn content(&self, kind: Option<&TUnion>) -> Content {
        let Some(kind) = kind else {
            return Content::Any;
        };
        let mut atoms = atoms(kind);
        atoms.retain(|atomic| !atomic.is_null());
        let mut contents: Vec<_> = atoms.into_iter().map(|atomic| self.part(atomic)).collect();
        contents.dedup();
        match contents.as_slice() {
            [] => Content::Absent,
            [content] => *content,
            contents if contents.iter().any(is_a_text) => Content::Text,
            contents if contents.iter().all(is_no_date) => Content::NoDate,
            _ => Content::Any,
        }
    }

    fn part(&self, atomic: &TAtomic) -> Content {
        match atomic {
            TAtomic::Scalar(TScalar::Integer(_) | TScalar::Float(_)) => Content::Number,
            TAtomic::Scalar(TScalar::Bool(_)) | TAtomic::Array(_) => Content::NoDate,
            TAtomic::Scalar(TScalar::String(_)) => match literal_text(atomic).map(str::from_utf8) {
                Some(Ok(text)) => Content::Literal {
                    is_absolute: is_absolute(text),
                    is_complete: is_complete(text),
                },
                _ => Content::Text,
            },
            TAtomic::Object(object) => match object.get_name() {
                Some(class) if self.is_a_moment(class.as_bytes()) => Content::Date,
                _ => Content::Any,
            },
            _ => Content::Any,
        }
    }

    fn is_a_moment(&self, class: &[u8]) -> bool {
        self.classes.codebase.is_instance_of(class, MOMENT)
    }
}

fn is_a_text(content: &Content) -> bool {
    matches!(content, Content::Text | Content::Literal { .. })
}

fn is_no_date(content: &Content) -> bool {
    matches!(content, Content::Number | Content::NoDate)
}
