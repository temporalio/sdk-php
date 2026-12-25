mod arrays;
mod assigned;
mod calls;
mod outside;
mod passes;
mod scope;
mod through;
mod written;

use super::{Bind, Made, cases, file, turn};
use crate::declaration::Signature;
use crate::index::scope::Scope;
use crate::late::Routine;
use passes::Passes;
use scope::Place;
use std::rc::Rc;
use twa_ir::graph::{FunctionId, Name};

impl Bind<'_> {
    pub(super) fn ready_routine(&self, function: FunctionId) -> Routine {
        match self.made.get(function) {
            None => self.ready_source(function, None, None),
            Some(Made::Scoped { function, scope, called, given }) => self.ready_source(function, Some((scope, called)), given),
            Some(Made::Routine(routine) | Made::Shared { routine, .. } | Made::Within { routine, .. }) => {
                Passes::new(self, Place { function, shape: None, has_object: true, scope: None, given: None }).run(&routine)
            }
            Some(Made::Outside(function)) => self.without_body(function),
            Some(Made::Following) => turn::following(),
            Some(Made::Turn { iteration, is_shared }) => turn::turn(iteration, is_shared),
            Some(Made::Case { class, name }) => cases::case(self.index, &class, &name),
            Some(Made::Cases { class, kind }) => kind.routine(self, &class),
            Some(Made::File { main, path, is_once }) => file::file(main, &path, is_once),
            Some(Made::Loop(own)) => own.routine(),
            Some(Made::Native(function)) => through::native(self, function),
            Some(Made::Absent) => through::absent(),
            Some(Made::Library { class, method }) => through::library(self, &class, &method),
        }
    }

    fn ready_source(&self, function: FunctionId, scope: Option<(Rc<Scope>, Name)>, given: Option<FunctionId>) -> Routine {
        let source = self.index.routine(function);

        let Signature { shape, has_object, .. } = *source.signature;

        Passes::new(self, Place { function, shape: Some(shape), has_object, scope, given }).run(&source.routine)
    }
}
