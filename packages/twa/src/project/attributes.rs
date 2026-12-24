use super::Project;
use crate::ast::Attribute;
use crate::error::Result;

impl Project {
    pub(super) fn attribute_text(&self, attribute: &Attribute, name: &str, class: &str) -> Result<Option<String>> {
        let argument = attribute.arguments.iter().enumerate().find(|(index, argument)| match &argument.name {
            Some(other) => other == name,
            None => *index == 0,
        });

        argument.map(|(_, argument)| self.text(&argument.value, class)).transpose()
    }
}

pub fn attribute<'a>(lists: impl IntoIterator<Item = &'a Vec<Attribute>>, name: &str) -> Option<&'a Attribute> {
    lists.into_iter().flatten().find(|attribute| attribute.name == name)
}
