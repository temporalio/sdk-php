use super::missing::{Gap, Missing, Role};
use super::scope::Scope;
use crate::declaration::{Attribute, ClassDeclaration, Flags, Signature, Type};
use indexmap::IndexMap;
use std::rc::Rc;
use twa_ir::graph::{FunctionId, Name};

pub struct Method {
    pub name: Name,
    pub function: FunctionId,
    pub signature: Rc<Signature>,
    pub flags: Flags,
    pub scope: Rc<Scope>,
    pub declared_in: Name,
}

pub struct ClassConstant {
    pub name: Name,
    pub flags: Flags,
    pub hint: Option<Type>,
    pub value: Option<FunctionId>,
    pub is_case: bool,
    pub attributes: Vec<Attribute>,
    pub scope: Rc<Scope>,
    pub declared_in: Name,
}

#[derive(Clone)]
pub struct Property {
    pub name: Name,
    pub flags: Flags,
    pub hint: Option<Type>,
    pub default: Option<FunctionId>,
    pub get: Option<FunctionId>,
    pub set: Option<FunctionId>,
    pub is_promoted: bool,
    pub is_virtual: bool,
    pub attributes: Vec<Attribute>,
    pub scope: Rc<Scope>,
    pub declared_in: Name,
}

pub struct Class {
    pub declaration: Rc<ClassDeclaration>,
    pub scope: Rc<Scope>,
    pub parent: Option<Rc<Class>>,
    pub interfaces: Vec<Rc<Class>>,
    pub traits: Vec<Rc<Class>>,
    pub constants: IndexMap<Name, Rc<ClassConstant>>,
    pub properties: IndexMap<Name, Rc<Property>>,
    pub methods: IndexMap<Name, Rc<Method>>,
    pub fulfilled: Vec<Rc<Method>>,
    pub gaps: Vec<Gap>,
}

impl Property {
    pub fn is_without_value(&self) -> bool {
        self.hint.is_some() && self.default.is_none()
    }
}

impl Class {
    pub fn name(&self) -> &Name {
        &self.declaration.name
    }

    pub fn is_named(&self, name: &str) -> bool {
        self.declaration.name.eq_ignore_ascii_case(name)
    }

    pub fn has_ancestor(&self, name: &str) -> bool {
        self.line().any(|class| class.is_named(name)) || self.interfaces.iter().any(|interface| interface.is_named(name))
    }

    pub fn instance_properties(&self) -> IndexMap<&Name, &Rc<Property>> {
        let mut all = IndexMap::new();
        for property in self.line().flat_map(|class| class.properties.values()).filter(|property| !property.flags.is_static) {
            all.entry(&property.name).or_insert(property);
        }

        all
    }

    pub fn instance_property(&self, name: &str) -> Option<&Rc<Property>> {
        self.line().find_map(|class| class.properties.get(name).filter(|property| !property.flags.is_static))
    }

    fn line(&self) -> impl Iterator<Item = &Self> {
        std::iter::successors(Some(self), |class| class.parent.as_deref())
    }

    pub fn method(&self, name: &str) -> Result<Option<Rc<Method>>, Missing> {
        let found = self.methods.get(&*name.to_ascii_lowercase()).cloned();
        if found.as_ref().is_some_and(|method| Rc::ptr_eq(&method.scope, &self.scope)) {
            return Ok(found);
        }
        if let Some(missing) = self.missing(Role::Trait).or(self.missing(Role::Parent)) {
            return Err(missing);
        }
        if let Some(parent) = &self.parent {
            parent.method(name)?;
        }
        match self.missing_ancestor(Role::Interface) {
            Some(missing) if found.is_none() => Err(missing),
            _ => Ok(found),
        }
    }

    pub fn missing(&self, role: Role) -> Option<Missing> {
        self.gaps.iter().find_map(|gap| match gap {
            Gap::Class { role: known, missing } if *known == role => Some(missing.clone()),
            _ => None,
        })
    }

    pub fn missing_ancestor(&self, role: Role) -> Option<Missing> {
        let above = || self.parent.iter().chain(&self.interfaces).find_map(|class| class.missing_ancestor(role));

        self.missing(role).or_else(above)
    }
}
