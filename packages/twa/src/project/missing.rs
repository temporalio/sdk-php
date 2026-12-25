use super::Project;
use super::php_classes::is_built_in;
use crate::error::Result;
use crate::php::is_php_class;

impl Project {
    pub fn has_no_source(&self, class: &str) -> Result<bool> {
        Ok(!is_built_in(class) && !is_php_class(class) && self.find(class)?.is_none())
    }
}
