use super::origins::{Origins, Search};
use crate::ast::{Argument, Expr, Function, Node};
use crate::types::{Environment, expressions, statements};
use std::rc::Rc;

const GIVES_THE_ELEMENTS: [(&str, usize, usize); 4] = [("array_filter", 0, 1), ("array_filter_true", 0, 1), ("array_map", 1, 0), ("array_walk", 0, 1)];

impl Search<'_, '_> {
    pub(super) fn element_for_a_callback(&self, position: usize, environment: &Rc<Environment>) -> Origins {
        let Some(parent) = environment.parent.as_ref().filter(|_| position == 0) else { return Origins::open() };
        let calls = statements(&parent.function.body).into_iter().flat_map(expressions);
        let arrays = calls.filter_map(|call| array_for(call, &environment.function));

        arrays.map(|array| self.item(self.of(array, parent), None)).fold(Origins::default(), Origins::join).or_open()
    }
}

fn array_for<'e>(call: &'e Expr, callback: &Rc<Function>) -> Option<&'e Expr> {
    let (Node::Function { name, arguments, .. } | Node::StaticMethod { name, arguments, .. }) = &call.node else { return None };
    let (_, array, function) = GIVES_THE_ELEMENTS.iter().find(|(other, ..)| other == name)?;
    let value = |position: usize| arguments.get(position).map(|argument: &Argument| &argument.value);

    value(*function).filter(|value| matches!(&value.node, Node::Closure(closure) if Rc::ptr_eq(closure, callback)))?;
    value(*array)
}
