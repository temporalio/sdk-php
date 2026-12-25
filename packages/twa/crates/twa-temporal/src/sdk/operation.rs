use twa_ir::graph::Constant;
use twa_ir::value::Content;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Activity,
    LocalActivity,
    ChildWorkflow,
    Nexus,
    External,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Operation {
    pub kind: Kind,
    pub names: Vec<String>,
}

impl Operation {
    pub(super) fn named(kind: Kind, name: &Content) -> Self {
        let text = |constant: &Constant| if let Constant::Text(text) = constant { String::from_utf8(text.to_vec()).ok() } else { None };

        Self { kind, names: name.constants().filter_map(text).collect() }
    }
}
