use super::{CONSTRUCTOR, Compiler};
use crate::ast::{Node, Statement};
use crate::routine::Frame;
use std::rc::Rc;

impl Compiler<'_> {
    pub(super) fn may_miss_a_write(&self, class: &str, initialization: &[Statement], frame: &Rc<Frame>) -> bool {
        class == self.workflow && !self.follows_the_start(frame) && self.can_throw(class, initialization, &mut vec![])
    }

    fn follows_the_start(&self, frame: &Rc<Frame>) -> bool {
        let mut frames = std::iter::successors(Some(frame), |frame| frame.parent.as_ref());

        frames.any(|frame| self.main.as_ref().is_some_and(|main| Rc::ptr_eq(main, &frame.environment.function)))
    }

    fn can_throw(&self, scope: &str, statements: &[Statement], seen: &mut Vec<String>) -> bool {
        let mut throws = false;
        let mut called = vec![];
        for statement in statements {
            throws |= statement.any(&mut |node| {
                match node {
                    Node::New { class, .. } => called.push((class.clone(), CONSTRUCTOR.to_string())),
                    Node::StaticMethod { class, name, .. } => called.push((if class == "self" { scope.into() } else { class.clone() }, name.clone())),
                    Node::Method { owner, name, .. } if matches!(&owner.node, Node::Variable(this) if this == "this") => {
                        called.push((scope.into(), name.clone()))
                    }
                    _ => {}
                }
                matches!(node, Node::Throw(_))
            });
        }

        throws || called.into_iter().any(|(class, name)| self.call_can_throw(&class, &name, seen))
    }

    fn call_can_throw(&self, class: &str, name: &str, seen: &mut Vec<String>) -> bool {
        let key = format!("{class}::{name}");
        if !self.project.is_own(class) || seen.contains(&key) {
            return false;
        }
        seen.push(key);

        self.project.method(class, name).ok().flatten().is_some_and(|method| self.can_throw(class, &method.body, seen))
    }
}
