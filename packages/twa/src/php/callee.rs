use super::body::Body;
use super::callees::{Callee, Callees, Member};
use super::classes::any_answer;
use super::owner::Owner;
use super::reason::{NO_CLASS, NO_FUNCTION};
use super::written::Arguments;
use mago_span::HasSpan;
use mago_syntax::cst::{AnonymousClass, Call, Expression, Instantiation, PartialApplication};
use mago_word::Word;

impl<'arena> Body<'_, 'arena> {
    pub(super) fn call(&mut self, call: &'arena Call<'arena>) {
        let (at, target) = match call {
            Call::Function(call) => (call.function.span(), self.function(call.function)),
            Call::Method(call) => (call.method.span(), self.method(call.object, &call.method)),
            Call::NullSafeMethod(call) => {
                (call.method.span(), self.method(call.object, &call.method))
            }
            Call::StaticMethod(call) => (
                call.method.span(),
                self.static_method(call.class, &call.method),
            ),
        };
        let list = call.get_argument_list();
        self.implicit_of_arguments(&target, list);
        let objects = usize::from(self.gives_an_object_first(call, &target));
        let arguments = self.arguments(&target, list.arguments.iter().skip(objects));
        self.record(at, |body| body.name_of_call(call), target, arguments);
    }

    pub(super) fn partial(&self, partial: &'arena PartialApplication<'arena>) -> Callees {
        match partial {
            PartialApplication::Function(partial) => self.function(partial.function),
            PartialApplication::Method(partial) => self.method(partial.object, &partial.method),
            PartialApplication::StaticMethod(partial) => {
                self.static_method(partial.class, &partial.method)
            }
        }
    }

    pub(super) fn create(&mut self, new: &'arena Instantiation<'arena>) {
        let answers = self.owners(new.class).into_iter().map(|owner| match owner {
            Ok(Owner::Exactly(class)) => Ok(self.classes.constructor(class)),
            Ok(Owner::AnyOf(class)) => Ok(self.classes.any_constructor(class)),
            Err(reason) => Ok(Callees::unknown(reason)),
        });
        let target = any_answer(answers).unwrap_or_else(Callees::unknown);
        let target = self.of_caller(self.owner_of_caller(new.class), Member::Constructor, target);
        if let Some(list) = &new.argument_list {
            self.implicit_of_arguments(&target, list);
        }
        let arguments = new.argument_list.as_ref();
        let arguments = arguments.map_or_else(Arguments::default, |list| {
            self.arguments(&target, list.arguments.iter())
        });
        let name = |body: &Self| body.name_of_constructor(new.class);
        self.record(new.new.span(), name, target, arguments);
    }

    pub(super) fn create_anonymous(&mut self, class: &'arena AnonymousClass<'arena>, name: Word) {
        let found = self.classes.find(name.as_bytes());
        let target = found.map_or(Callees::unknown(NO_CLASS), |class| {
            self.classes.constructor(class)
        });
        let arguments = class.argument_list.as_ref();
        let arguments = arguments.map_or_else(Arguments::default, |list| {
            self.arguments_of_anonymous(&target, list)
        });
        let name = |_: &Self| format!("{name}::__construct");
        self.record(class.new.span(), name, target, arguments);
    }

    fn function(&self, function: &'arena Expression<'arena>) -> Callees {
        let Expression::Identifier(name) = function.unparenthesized() else {
            return self.called_value(function);
        };
        let is_global = name.is_local() && !self.names.is_imported(name);
        let found = self.classes.function(self.names.get(name));
        let found = found.or_else(|| is_global.then(|| self.classes.function(name.value()))?);
        found.map_or(Callees::unknown(NO_FUNCTION), |function| {
            Callee::ForAnyClass(function).into()
        })
    }
}
