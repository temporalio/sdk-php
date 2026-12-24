use super::Project;
use super::attributes::attribute;
use crate::ast::{At, Function};
use crate::error::{Error, INSTALL, Result};
use std::rc::Rc;

impl Project {
    pub fn activity(&self, at: &At, class: &str, method: &str) -> Result<(String, Rc<Function>, bool)> {
        let lineage = self.lineage(class)?;
        let local = attribute(lineage.iter().map(|class| &class.attributes), "Temporal\\Activity\\LocalActivityInterface");
        let interface = local
            .or_else(|| attribute(lineage.iter().map(|class| &class.attributes), "Temporal\\Activity\\ActivityInterface"))
            .ok_or_else(|| Error::at(at, format!("The class {class} is not an activity")))?;
        let function = self.method(class, method)?.ok_or_else(|| Error::at(at, format!("The activity {class}::{method}() does not exist")))?;
        let declared = lineage.iter().flat_map(|class| &class.methods).filter(|other| other.name.eq_ignore_ascii_case(method));
        let name = match attribute(declared.map(|method| &method.attributes), "Temporal\\Activity\\ActivityMethod") {
            Some(attribute) => self.attribute_text(attribute, "name", class)?,
            None => None,
        };
        let prefix = self.attribute_text(interface, "prefix", class)?.unwrap_or_default();

        Ok((format!("{prefix}{}", name.unwrap_or_else(|| method.into())), function, local.is_some()))
    }

    pub fn has_no_activity(&self, at: &At, class: &str, method: &str) -> Result<bool> {
        let lineage = self.lineage(class)?;
        if lineage.is_empty() {
            let reason = format!("Unsupported activity stub of the class {class}, which has no source in the project");
            return Err(Error::refused(at, reason, &INSTALL));
        }
        for parent in lineage.iter().flat_map(|class| &class.parents) {
            if self.find(parent)?.is_none() {
                return Ok(false);
            }
        }
        let attributes = ["Temporal\\Activity\\LocalActivityInterface", "Temporal\\Activity\\ActivityInterface"];
        let is_activity = attributes.iter().any(|name| attribute(lineage.iter().map(|class| &class.attributes), name).is_some());

        Ok(!is_activity || self.method(class, method)?.is_none_or(|found| found.name != method || found.is_static || !found.is_public))
    }
}
