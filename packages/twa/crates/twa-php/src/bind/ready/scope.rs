use crate::bind::{Bind, Global, Made};
use crate::declaration::Shape;
use crate::index::scope::Scope;
use crate::late::{Base, Callee, ClassReference, LatePlace};
use std::rc::Rc;
use twa_ir::graph::{FunctionId, Name, Operand, Slot};

pub(super) struct Place {
    pub function: FunctionId,
    pub shape: Option<Shape>,
    pub has_object: bool,
    pub scope: Option<(Rc<Scope>, Name)>,
    pub given: Option<FunctionId>,
}

impl Place {
    pub fn inner(&self, bind: &Bind<'_>, function: FunctionId) -> FunctionId {
        match &self.scope {
            Some((scope, called)) => bind.add(Made::Scoped { function, scope: scope.clone(), called: called.clone(), given: self.given }),
            None => function,
        }
    }

    pub fn operand(&self, bind: &Bind<'_>, operand: &mut Operand) {
        if let Operand::Function(function) = operand {
            *function = self.inner(bind, *function);
        }
    }

    pub fn class(&self, reference: &mut ClassReference) {
        let known = self.scope.as_ref().and_then(|(scope, called)| scope.reference(reference, called));
        if let (ClassReference::Relative(_), Some(name)) = (&*reference, known) {
            *reference = ClassReference::Named(name);
        }
    }

    pub fn callee(&self, callee: &mut Callee, receiver: Option<Slot>) {
        match callee {
            Callee::ClassMethod { class, name } => {
                let is_forward = matches!(class, ClassReference::Relative(_));
                self.class(class);
                if let (ClassReference::Named(class), true) = (&*class, is_forward || receiver.is_some()) {
                    *callee = Callee::Above { class: class.clone(), name: name.clone(), object: receiver.map(Operand::Slot), is_forward };
                }
            }
            Callee::New(class) => self.class(class),
            Callee::Function(_) | Callee::Value(_) | Callee::Method { .. } | Callee::Above { .. } | Callee::ParentHook { .. } => {}
        }
    }

    pub fn base(&self, base: &mut Base) {
        match base {
            Base::Late(LatePlace::ClassField { class, .. }) => self.class(class),
            Base::Late(LatePlace::Permanent(name)) if !matches!(self.shape, Some(Shape::Closure | Shape::Arrow)) => {
                let class = self.scope.as_ref().map_or("", |(scope, _)| &scope.class);
                *name = Global::Variable { function: self.function, class: class.into(), name: name.clone() }.name();
            }
            Base::Late(_) | Base::Slot(_) | Base::Global(_) | Base::Value(_) => {}
        }
    }
}
