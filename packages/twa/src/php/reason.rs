use crate::graph::Reason;

pub const NO_FUNCTION: Reason = "the function is not in the project";
pub const NO_CLASS: Reason = "the class is not in the project";
pub const NO_PARENT: Reason = "a parent of the class is not in the project";
pub const NO_METHOD: Reason = "the class does not have the method";
pub const NO_IMPLEMENTATION: Reason = "no class implements the method";
pub const NO_TYPE: Reason = "the expression has no type";
pub const NOT_AN_OBJECT: Reason = "the value is not an object";
pub const MIXED: Reason = "the type is mixed";
pub const ANY_OBJECT: Reason = "the object can have any class";
pub const ANY_CLASS: Reason = "the name of the class is not known";
pub const ANY_METHOD: Reason = "the name of the method is not known";
pub const ANY_CALLABLE: Reason = "the called value is not known";
pub const DATE: Reason = "the text of the date is not known";
pub const FORMAT: Reason = "the format of the date is not known";
pub const UNPACKED: Reason = "the arguments come from an unpacked array";
