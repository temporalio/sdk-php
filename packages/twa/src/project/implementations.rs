use super::Project;
use super::short_name::short_name;
use crate::ast::ClassKind;
use crate::error::Result;
use crate::parser;
use std::collections::BTreeSet;

const ACTIVITY_INTERFACE: &str = "ActivityInterface";

pub(crate) struct Implementation {
    pub activity: String,
    pub class: String,
    pub method: String,
}

pub(super) type Implementations = Vec<Implementation>;

impl Project {
    pub(crate) fn implementations(&self, activity: &str) -> Result<Vec<&Implementation>> {
        let all = self.index.implementations.get_or_init(|| Self::from_index(self.index()).read_implementations());

        all.as_ref().map(|all| all.iter().filter(|found| found.activity == activity).collect()).map_err(Clone::clone)
    }

    fn read_implementations(&self) -> Result<Implementations> {
        let mut found = vec![];
        for class in self.activity_classes()? {
            for method in self.methods(&class)?.into_iter().filter(|method| method.is_public && !method.is_static) {
                if let Ok((activity, ..)) = self.activity(&method.at, &class, &method.name) {
                    found.push(Implementation { activity, class: class.clone(), method: method.name.clone() });
                }
            }
        }

        Ok(found)
    }

    fn activity_classes(&self) -> Result<BTreeSet<String>> {
        let mut texts = self.own_texts()?;
        let mut names = vec![ACTIVITY_INTERFACE.to_string()];
        let mut classes = BTreeSet::new();
        let mut is_new = true;
        while is_new {
            is_new = false;
            for (text, path) in &mut texts {
                let has_name = |name: &String| text.windows(name.len()).any(|part| part == name.as_bytes());
                let Some(path) = path.take_if(|_| names.iter().any(has_name)) else { continue };
                is_new = true;
                for class in parser::parse(&path, &self.directory).map(|(classes, _)| classes).unwrap_or_default() {
                    let mut related = class.attributes.iter().map(|attribute| &attribute.name).chain(&class.parents);
                    if related.any(|other| names.iter().any(|name| short_name(other).ends_with(name.as_str()))) {
                        names.push(short_name(&class.name).to_string());
                    }
                    if class.kind == ClassKind::Class && !class.is_abstract {
                        classes.insert(class.name);
                    }
                }
            }
        }

        Ok(classes)
    }
}
