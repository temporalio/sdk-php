use twa_ir::graph::Name;

#[derive(Debug, PartialEq)]
pub struct Package {
    pub name: Name,
    pub requires: Vec<Name>,
}
