use super::Project;
use super::attributes::attribute;
use super::short_name::short_name;
use crate::ast::{At, ClassKind, Hint};
use crate::error::{Error, Result};

impl Project {
    pub fn nexus_operation(&self, class: &str, method: &str) -> Result<Option<(String, Option<Hint>)>> {
        let lineage = self.lineage(class)?;
        let Some(function) = self.method(class, method)?.filter(|function| function.name == method) else {
            return Ok(None);
        };
        let declared = lineage.iter().flat_map(|class| &class.methods).filter(|other| other.name.eq_ignore_ascii_case(method));
        let Some(operation) = attribute(declared.map(|method| &method.attributes), "Temporal\\Nexus\\Attribute\\Operation") else {
            return Ok(None);
        };
        let name = self.attribute_text(operation, "name", class)?.filter(|name| !name.is_empty());

        Ok(Some((name.unwrap_or_else(|| function.name.clone()), function.result.clone())))
    }

    pub fn nexus_service(&self, at: &At, class: &str) -> Result<String> {
        let contract = self.find(class)?.filter(|contract| contract.kind == ClassKind::Interface);
        let Some(service) = contract.as_ref().and_then(|contract| attribute([&contract.attributes], "Temporal\\Nexus\\Attribute\\Service")) else {
            return Err(Error::at(at, format!("The class {class} is not an interface with the attribute #[Service]")));
        };

        Ok(self.attribute_text(service, "name", class)?.filter(|name| !name.is_empty()).unwrap_or_else(|| short_name(class).into()))
    }
}
