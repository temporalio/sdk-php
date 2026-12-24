use super::php_classes::is_built_in;
use super::{Project, WORKFLOW_INTERFACE};
use crate::error::Result;
use crate::php::is_php_class;

impl Project {
    pub fn lacks_the_sdk_for(&self, class: &str) -> Result<bool> {
        Ok(class.starts_with("Temporal\\") && !self.exists(WORKFLOW_INTERFACE)?)
    }

    pub fn has_no_source(&self, class: &str) -> Result<bool> {
        Ok(!is_built_in(class) && !is_php_class(class) && self.find(class)?.is_none() && !self.lacks_the_sdk_for(class)?)
    }
}
