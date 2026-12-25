use super::Bind;
use super::here::Here;
use std::collections::BTreeSet;
use twa_ir::graph::{Constant, FunctionId, Key};
use twa_ir::value::{Atom, Content, Kinds, Shape};

impl Bind<'_> {
    pub(super) fn named_functions(&self, value: &Content) -> Vec<FunctionId> {
        let names = texts(value).into_iter().chain(value.array().into_iter().flat_map(pairs));

        names.filter_map(|name| self.named_function(name.trim_start_matches('\\'))).collect()
    }

    pub(super) fn functions_with_a_name(&self, value: &Content) -> BTreeSet<FunctionId> {
        if (value.kinds() & (Kinds::TEXT | Kinds::ARRAY)).is_empty() {
            return self.named_functions(value).into_iter().collect();
        }
        let classes = self.index.project_classes();
        let methods = classes.iter().flat_map(|class| self.methods(class, &Here::default())).filter(|(is_static, _)| *is_static);

        methods.map(|(_, function)| function).chain(self.index.project_functions()).collect()
    }

    fn named_function(&self, name: &str) -> Option<FunctionId> {
        let Some((class, method)) = name.split_once("::") else { return self.index.function(name).ok() };
        let class = self.index.class(class).ok()?;
        let method = class.method(method).ok()??;
        let is_own =
            method.flags.is_static && !method.flags.is_abstract && !self.is_of_library(&class, &method.name) && self.outside(method.function).is_none();

        is_own.then(|| self.scoped(&method, class.name()))
    }
}

fn pairs(shape: &Shape) -> Vec<String> {
    let part = |position| texts(&shape.get(Some(&Key::Int(position)), &mut vec![]).content);
    let methods = part(1);

    part(0).iter().flat_map(|class| methods.iter().map(move |method| format!("{class}::{method}"))).collect()
}

fn texts(content: &Content) -> Vec<String> {
    let text = |atom: &Atom| match atom {
        Atom::Constant(Constant::Text(text)) => Some(String::from_utf8_lossy(text).into_owned()),
        _ => None,
    };

    content.atoms().iter().filter_map(text).collect()
}
