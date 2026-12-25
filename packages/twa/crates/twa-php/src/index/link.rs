use super::Index;
use super::class::Class;
use super::missing::{Gap, Missing, Role};
use super::scope::Scope;
use super::world::World;
use super::{constants, interfaces, methods, properties};
use crate::declaration::{ClassDeclaration, ClassKind};
use indexmap::IndexMap;
use std::rc::Rc;
use twa_ir::graph::Name;

const LONGEST_CHAIN: usize = 500;

impl Index {
    pub fn class(&self, name: &str) -> Result<Rc<Class>, Missing> {
        let name = name.trim_start_matches('\\');
        let key = name.to_ascii_lowercase();
        if let Some(known) = self.classes.borrow().get(&key) {
            return known.clone();
        }
        let is_endless = self.linking.borrow().len() == LONGEST_CHAIN || self.linking.borrow().contains(&key);
        if is_endless {
            return Err(Missing::Endless(name.into()));
        }
        self.linking.borrow_mut().push(key.clone());
        let class = self.find(name).map(|declaration| Rc::new(link(self, declaration)));
        let class = class.or_else(|missing| if let Some(Some(original)) = self.alias(&key) { self.class(&original) } else { Err(missing) });
        self.linking.borrow_mut().pop();
        self.classes.borrow_mut().insert(key, class.clone());

        class
    }

    fn alias(&self, key: &str) -> Option<Option<String>> {
        [self.listed(), self.outside()].into_iter().find_map(|listing| listing.alias(key).cloned())
    }

    pub fn is_a(&self, class: &Class, target: &str) -> Result<bool, Missing> {
        let target = target.trim_start_matches('\\');
        if class.has_ancestor(target) {
            return Ok(true);
        }
        match self.class(target) {
            Ok(known) if !known.name().eq_ignore_ascii_case(target) => return self.is_a(class, known.name()),
            Err(missing) if self.alias(&target.to_ascii_lowercase()).is_some() => return Err(missing),
            _ => {}
        }
        let is_interface = self.class(target).map_or(true, |target| target.declaration.kind == ClassKind::Interface);
        let missing = class.missing_ancestor(Role::Parent).or_else(|| class.missing_ancestor(Role::Interface).filter(|_| is_interface));

        missing.map_or(Ok(false), Err)
    }
}

pub fn link(world: &dyn World, declaration: Rc<ClassDeclaration>) -> Class {
    let mut gaps = vec![];
    let mut related = |name: &Name, role: Role| {
        let found = world.class(name);
        found.map_err(|missing| gaps.push(Gap::Class { role, missing })).ok()
    };
    let parent = declaration.parent.as_ref().and_then(|name| related(name, Role::Parent));
    let direct: Vec<_> = interfaces::names(world, &declaration).iter().filter_map(|name| related(name, Role::Interface)).collect();
    let mut traits: Vec<Rc<Class>> = vec![];
    for used in declaration.traits.iter().filter_map(|name| related(name, Role::Trait)) {
        if !traits.iter().any(|known| Rc::ptr_eq(known, &used)) {
            traits.push(used);
        }
    }
    let mut class = Class {
        scope: Rc::new(Scope::of(&declaration)),
        interfaces: interfaces::all(parent.as_ref(), &direct),
        declaration,
        parent,
        traits,
        constants: IndexMap::new(),
        properties: IndexMap::new(),
        methods: IndexMap::new(),
        fulfilled: vec![],
        gaps,
    };
    methods::link(world, &mut class);
    if let Err(missing) = interfaces::add_text(world, &mut class) {
        class.gaps.push(Gap::Class { role: Role::Interface, missing });
    }
    constants::link(&mut class);
    properties::link(world, &mut class);

    class
}
