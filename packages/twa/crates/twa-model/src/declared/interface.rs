use std::rc::Rc;
use twa_ir::graph::Constant;
use twa_php::declaration::{Attribute, Visibility};
use twa_php::index::Index;
use twa_php::index::class::{Class, Method};
use twa_php::index::scope::Scope;
use twa_php::index::value::Value;

pub(crate) struct Interface<'i> {
    index: &'i Index,
    lineage: Vec<Rc<Class>>,
}

pub(crate) struct Arguments(Vec<(Option<Rc<str>>, Value)>);

impl<'i> Interface<'i> {
    pub fn of(index: &'i Index, class: &str) -> Option<Self> {
        let class = index.class(class).ok()?;
        let parents = std::iter::successors(Some(class.clone()), |class| class.parent.clone());
        let lineage = parents.chain(class.interfaces.iter().cloned()).collect();

        Some(Self { index, lineage })
    }

    pub fn name(&self) -> &str {
        self.lineage[0].name()
    }

    pub fn declaring(&self, attribute: &str) -> Option<(&Class, Arguments)> {
        self.lineage.iter().find_map(|class| Some((&**class, self.arguments(&class.declaration.attributes, attribute, &class.scope)?)))
    }

    pub fn method(&self, name: &str) -> Option<Rc<Method>> {
        let method = self.lineage.iter().find_map(|class| class.method(name).ok().flatten())?;
        let is_callable = method.flags.visibility == Visibility::Public && !method.flags.is_static && *method.name == *name;

        is_callable.then_some(method)
    }

    pub fn attribute(&self, method: &str, attribute: &str) -> Option<Arguments> {
        self.lineage.iter().find_map(|class| {
            let method = class.methods.get(&*method.to_ascii_lowercase())?;

            self.arguments(&method.signature.attributes, attribute, &method.scope)
        })
    }

    pub fn methods(&self, attribute: &str) -> Vec<(Rc<Method>, Arguments)> {
        let methods = self.lineage.iter().flat_map(|class| class.methods.values());

        methods.filter_map(|method| Some((method.clone(), self.arguments(&method.signature.attributes, attribute, &method.scope)?))).collect()
    }

    pub fn result(&self, method: &Method) -> String {
        method.signature.result.as_ref().map_or_else(|| "mixed".into(), |result| method.scope.hint(result).to_string())
    }

    fn arguments(&self, attributes: &[Attribute], name: &str, scope: &Scope) -> Option<Arguments> {
        let attribute = attributes.iter().find(|attribute| attribute.name.eq_ignore_ascii_case(name))?;

        Some(Arguments(self.index.attribute_arguments(attribute, scope)))
    }
}

impl Arguments {
    pub fn text(&self, position: usize, name: &str) -> Option<String> {
        match self.get(position, name)? {
            Value::Constant(Constant::Text(text)) => Some(String::from_utf8_lossy(text).into()),
            _ => None,
        }
    }

    pub fn number(&self, position: usize, name: &str) -> Option<i64> {
        if let Value::Constant(Constant::Int(number)) = self.get(position, name)? { Some(*number) } else { None }
    }

    fn get(&self, position: usize, name: &str) -> Option<&Value> {
        let named = self.0.iter().find(|(own, _)| own.as_deref() == Some(name));

        named.or_else(|| self.0.get(position).filter(|(own, _)| own.is_none())).map(|(_, value)| value)
    }
}

pub(crate) fn short_name(class: &str) -> &str {
    class.rsplit('\\').next().unwrap_or(class)
}
