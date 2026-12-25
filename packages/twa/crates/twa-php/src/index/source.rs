use super::package::Package;
use std::borrow::Cow;
use std::path::PathBuf;
use std::rc::Rc;
use twa_ir::graph::Name;

#[derive(Clone, Debug, PartialEq)]
pub enum Origin {
    Project,
    Package(Rc<Package>),
    Library,
    Php,
}

#[derive(Clone, Debug)]
pub enum Text {
    File(PathBuf),
    Embedded(&'static str),
}

#[derive(Clone, Debug)]
pub struct Source {
    pub path: Name,
    pub text: Text,
    pub origin: Origin,
}

impl Text {
    pub fn read(&self) -> std::io::Result<Cow<'static, [u8]>> {
        match self {
            Self::File(path) => std::fs::read(path).map(Cow::Owned),
            Self::Embedded(text) => Ok(Cow::Borrowed(text.as_bytes())),
        }
    }
}
