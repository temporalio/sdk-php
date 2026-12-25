use crate::ast::{Class, ClassKind};
use crate::error::{Error, INSTALL, Result};
use crate::php::is_php_class;
use crate::project::{Project, is_built_in};

const PHP_INTERFACES: [&str; 11] = [
    "Throwable",
    "Stringable",
    "Countable",
    "Traversable",
    "Iterator",
    "IteratorAggregate",
    "ArrayAccess",
    "JsonSerializable",
    "UnitEnum",
    "BackedEnum",
    "DateTimeInterface",
];

pub struct Absent {
    pub class: String,
    pub child: String,
}

impl Absent {
    pub fn refusal(&self, class: &str, target: &str) -> Error {
        let Self { class: absent, child } = self;

        Error::Project(format!(
            "The tool does not know if {class} is an instance of {target}, because {absent}, a parent of {child}, has no source in the project. {}",
            INSTALL.text()
        ))
    }
}

impl Project {
    pub fn decided_is_a(&self, class: &str, target: &str) -> Result<bool> {
        match self.absent_link(class, target)? {
            Some(absent) => Err(absent.refusal(class, target)),
            None => self.is_a(class, target),
        }
    }

    pub fn absent_link(&self, class: &str, target: &str) -> Result<Option<Absent>> {
        if self.is_a(class, target)? {
            return Ok(None);
        }
        let targets_a_class = self.is_class(target)?;
        self.absent_parent(class, |child, parent| {
            let is_interface = child.base.as_deref() != Some(parent);
            let can_be_target = !(targets_a_class && is_interface) && (is_php_class(target) || is_built_in(target) || !is_php_class(parent));

            can_be_target && !child.traits.iter().any(|name| name == parent)
        })
    }

    pub fn absent_code(&self, class: &str) -> Result<Option<Absent>> {
        self.absent_parent(class, |child, parent| {
            let has_code = child.base.as_deref() == Some(parent) || child.traits.iter().any(|name| name == parent);

            has_code && !is_php_class(parent)
        })
    }

    pub fn accept_parents(&self, class: &str) -> Result<()> {
        match self.absent_parent(class, |_, parent| !is_php_class(parent))? {
            Some(Absent { class: absent, child }) => Err(Error::Project(format!(
                "The tool does not know the methods and the messages of the workflow {class}, because {absent}, a parent of {child}, has no source in the project. {}",
                INSTALL.text()
            ))),
            None => Ok(()),
        }
    }

    fn absent_parent(&self, class: &str, matters: impl Fn(&Class, &str) -> bool) -> Result<Option<Absent>> {
        for child in self.lineage(class)? {
            for parent in &child.parents {
                if matters(&child, parent) && !self.exists(parent)? {
                    return Ok(Some(Absent { class: parent.clone(), child: child.name.clone() }));
                }
            }
        }

        Ok(None)
    }

    fn is_class(&self, name: &str) -> Result<bool> {
        Ok(match self.find(name)? {
            Some(class) => class.kind == ClassKind::Class,
            None => is_built_in(name) && !PHP_INTERFACES.contains(&name),
        })
    }
}
