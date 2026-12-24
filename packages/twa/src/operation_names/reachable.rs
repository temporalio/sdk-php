use super::origins::Search;
use crate::ast::{Function, Hint, Node, Statement};
use crate::types::{Environment, expressions, statements};
use std::collections::HashMap;
use std::rc::Rc;

impl Search<'_, '_> {
    pub(super) fn method_environment(&self, class: &str, method: Rc<Function>) -> Rc<Environment> {
        Environment::new(class, method.scope.clone(), method, HashMap::new(), None)
    }

    pub(super) fn reachable_methods(&self) -> Rc<Vec<Rc<Environment>>> {
        self.types.reachable_methods.get_or_init(|| Rc::new(self.find_methods())).clone()
    }

    fn find_methods(&self) -> Vec<Rc<Environment>> {
        let project = self.types.project;
        let mut classes = vec![self.types.instance.borrow().clone()];
        let mut methods: Vec<Rc<Environment>> = vec![];
        let mut next = 0;
        while let Some(class) = classes.get(next).cloned() {
            next += 1;
            let mut named = vec![];
            for property in project.properties(&class).unwrap_or_default() {
                hinted(property.hint.as_ref(), &mut named);
            }
            for method in project.methods(&class).unwrap_or_default() {
                method.parameters.iter().for_each(|parameter| hinted(parameter.hint.as_ref(), &mut named));
                hinted(method.result.as_ref(), &mut named);
                named_in(&method.body, &mut named);
                methods.push(self.method_environment(&class, method));
            }
            for name in named {
                if project.is_own(&name) && !classes.contains(&name) {
                    classes.push(name);
                }
            }
        }

        methods
    }
}

fn named_in(body: &[Statement], named: &mut Vec<String>) {
    for expression in statements(body).into_iter().flat_map(expressions) {
        match &expression.node {
            Node::New { class, .. } | Node::StaticMethod { class, .. } => named.push(class.clone()),
            Node::Closure(function) => named_in(&function.body, named),
            _ => {}
        }
    }
}

fn hinted(hint: Option<&Hint>, named: &mut Vec<String>) {
    match hint {
        Some(Hint::Name(name)) => named.push(name.clone()),
        Some(Hint::Nullable(inner)) => hinted(Some(inner), named),
        Some(Hint::Union(members)) => members.iter().for_each(|member| hinted(Some(member), named)),
        _ => {}
    }
}
