use super::object::{Class, ClassConstant, ClassId, Constant, Function, Property, StaticProperty, StaticState};
use super::{Engine, Outcome};
use crate::value::Name;
use indexmap::IndexMap;
use std::cell::{Cell as Flag, RefCell};
use std::rc::Rc;
use twa_ir::graph::FunctionId;
use twa_php::declaration::{ClassDeclaration, Visibility};
use twa_php::index::class::{self as index, Method};
use twa_php::index::link::link;
use twa_php::index::missing::Missing;
use twa_php::index::world::World;
use twa_php::source;

impl World for Engine<'_> {
    fn routine(&self, id: FunctionId) -> Rc<source::Function> {
        self.compiled[id.0 as usize].clone()
    }

    fn class(&self, name: &str) -> Result<Rc<index::Class>, Missing> {
        let class = self.classes.get(&*name.to_ascii_lowercase());

        class.map(|class| class.linked.clone()).ok_or_else(|| Missing::Absent(name.into()))
    }
}

impl Engine<'_> {
    pub fn link(&mut self, declaration: &Rc<ClassDeclaration>) -> Outcome<()> {
        self.linking.push(declaration.name.to_ascii_lowercase().into());
        let result = self.link_class(declaration);
        self.linking.pop();

        result
    }

    fn link_class(&mut self, declaration: &Rc<ClassDeclaration>) -> Outcome<()> {
        self.load_relatives(declaration)?;
        let linked = link(self, declaration.clone());
        self.check_class(&linked)?;
        let name: Name = declaration.name.to_ascii_lowercase().into();
        if self.classes.contains_key(&name) {
            return Err(self.unknown("Class", "a class declared during its own declaration"));
        }
        let class = Rc::new(self.run_time_class(Rc::new(linked)));
        self.next_class += 1;
        self.classes_by_id.insert(class.id, class.clone());
        self.classes.insert(name, class);

        Ok(())
    }

    fn run_time_class(&self, linked: Rc<index::Class>) -> Class {
        let run_time = |class: &Rc<index::Class>| self.classes[&*class.name().to_ascii_lowercase()].clone();
        let mut class = Class {
            id: self.next_class,
            name: linked.name().clone(),
            parent: linked.parent.as_ref().map(run_time),
            interfaces: linked.interfaces.iter().map(run_time).collect(),
            constants: IndexMap::new(),
            slots: vec![],
            properties: IndexMap::new(),
            statics: IndexMap::new(),
            methods: IndexMap::new(),
            defaults: RefCell::default(),
            is_checked: Flag::new(false),
            linked,
        };
        class.methods = self.methods_of(&class);
        class.constants = constants_of(&class);
        self.add_properties(&mut class);

        class
    }

    fn methods_of(&self, class: &Class) -> IndexMap<Name, Rc<Function>> {
        let inherited = |name: &Name, method: &Rc<Method>| {
            let source = class.relatives().find(|known| known.linked.methods.get(name).is_some_and(|known| Rc::ptr_eq(known, method)));

            source.map(|source| source.methods[name].clone())
        };
        let own = |method: &Method| {
            let function = self.function_in(method.function, class.id, &class.name);

            Rc::new(Function { name: method.name.clone(), flags: method.flags, ..function })
        };

        class.linked.methods.iter().map(|(name, method)| (name.clone(), inherited(name, method).unwrap_or_else(|| own(method)))).collect()
    }

    fn add_properties(&self, class: &mut Class) {
        if let Some(parent) = &class.parent {
            class.slots.clone_from(&parent.slots);
            class.properties.clone_from(&parent.properties);
            class.statics.clone_from(&parent.statics);
        }
        for (name, linked) in &class.linked.clone().properties {
            let source = class.relatives().find(|known| known.linked.properties.get(name).is_some_and(|known| Rc::ptr_eq(known, linked)));
            if linked.flags.is_static {
                let inherited = source.map(|source| source.statics[name].clone());
                let own = || StaticProperty { property: self.property_of(class, linked), state: Rc::new(RefCell::new(StaticState::Pending)) };
                let property = inherited.unwrap_or_else(own);
                class.statics.insert(name.clone(), property);
                continue;
            }
            let property = source.map_or_else(|| self.property_of(class, linked), |source| source.slots[source.properties[name]].clone());
            class.statics.shift_remove(name);
            match class.properties.get(name).copied().filter(|position| class.slots[*position].flags.visibility != Visibility::Private) {
                Some(position) => class.slots[position] = property,
                None => {
                    class.properties.insert(name.clone(), class.slots.len());
                    class.slots.push(property);
                }
            }
        }
    }

    fn property_of(&self, class: &Class, linked: &index::Property) -> Rc<Property> {
        let inherited = |id: FunctionId| {
            let known = class.relatives().filter_map(|known| known.properties.get(&linked.name).map(|position| &known.slots[*position]));
            let mut hooks = known.flat_map(|property| property.get.iter().chain(&property.set));

            hooks.find(|hook| hook.id == id).cloned()
        };
        let hook = |id: FunctionId| inherited(id).unwrap_or_else(|| Rc::new(self.function_in(id, class.id, &class.name)));

        Rc::new(Property {
            name: linked.name.clone(),
            flags: linked.flags,
            hint: linked.hint.clone(),
            default: linked.default,
            get: linked.get.map(hook),
            set: linked.set.map(hook),
            scope: class.id,
            owner: class.name.clone(),
            is_promoted: linked.is_promoted,
            is_virtual: linked.is_virtual,
        })
    }

    fn function_in(&self, id: FunctionId, scope: ClassId, owner: &Name) -> Function {
        Function { scope: Some(scope), owner: Some(owner.clone()), ..self.function(id, None) }
    }
}

fn constants_of(class: &Class) -> IndexMap<Name, Rc<ClassConstant>> {
    let inherited = |name: &Name, constant: &Rc<index::ClassConstant>| {
        let source = class.relatives().find(|known| known.linked.constants.get(name).is_some_and(|known| Rc::ptr_eq(known, constant)));

        source.map(|source| source.constants[name].clone())
    };
    let own = |constant: &index::ClassConstant| {
        Rc::new(ClassConstant {
            name: constant.name.clone(),
            flags: constant.flags,
            hint: constant.hint.clone(),
            scope: class.id,
            owner: class.name.clone(),
            is_case: constant.is_case,
            attributes: constant.attributes.clone(),
            is_warning: Flag::new(false),
            routine: constant.value,
            state: RefCell::new(Constant::Pending(constant.value)),
        })
    };

    class.linked.constants.iter().map(|(name, constant)| (name.clone(), inherited(name, constant).unwrap_or_else(|| own(constant)))).collect()
}
