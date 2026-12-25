use super::call::{plain, values};
use super::content::written;
use super::fit::Fits;
use super::target::CONSTRUCTOR;
use super::{Bind, Steps};
use crate::declaration::{ClassKind, Type};
use crate::index::class::{Class, Property};
use crate::index::value::Value;
use crate::language;
use crate::language::Operator;
use crate::late::Called;
use std::rc::Rc;
use twa_ir::graph::{Argument, Constant, Creation, FunctionId, Instruction, Name, Operand, Reach};
use twa_ir::value::Classes;
use twa_ir::values::Destructor;

const DESTRUCTOR: &str = "__destruct";
const WITH_PLACE: &str = "ErrorException";

impl Bind<'_> {
    pub(super) fn new_object(&self, class: &Class, constructor: Option<FunctionId>, called: &Called, steps: &mut Steps<'_>) -> Operand {
        let method = match class.method(CONSTRUCTOR) {
            Ok(method) => method,
            Err(missing) => return steps.unknown("Instantiation", format!("the class {missing}"), values(called)),
        };
        if self.is_of_library(class, CONSTRUCTOR) {
            return self.library_call(class, CONSTRUCTOR, method.as_deref(), None, called, steps);
        }
        if class.declaration.kind != ClassKind::Class || class.declaration.flags.is_abstract {
            return steps.unknown("Instantiation", format!("an object of {}", class.name()), values(called));
        }
        let native = method.as_ref().and_then(|method| language::method(&method.declared_in, CONSTRUCTOR));
        if self.is_a(class.name(), "Throwable") && native.is_some_and(|native| called.arguments.len() <= native.parameters().len()) {
            return self.throwable(class, called, steps);
        }
        if constructor.is_none() && native.is_none() && called.arguments.iter().any(|argument| matches!(argument, Argument::Named(..))) {
            return steps.unknown("Instantiation", format!("a name for an argument of {}", class.name()), Reach::Nothing);
        }
        if self.has_wrong_default(class) {
            return steps.unknown("Instantiation", format!("an object of {} with a default value of a different type", class.name()), values(called));
        }
        if self.has_open_value(class) {
            steps.unknown("Instantiation", format!("an object of {} with a constant expression that is not known", class.name()), Reach::Nothing);
        }
        let object = self.empty_object(class, steps);
        if let Some(native) = native {
            self.native(native, Some(object.clone()), called, steps);
        } else if let Some(function) = constructor {
            let method =
                steps.emit(Instruction::New(Creation::Method { owner: object.clone(), targets: vec![(class.name().clone(), self.left_out(function, steps))] }));
            steps.emit(Instruction::Call(method, called.arguments.clone()));
        }
        self.destroyed(class, &object, steps);

        object
    }

    fn throwable(&self, class: &Class, called: &Called, steps: &mut Steps<'_>) -> Operand {
        let Some(arguments) = plain(&called.arguments) else {
            return steps.unknown("Instantiation", format!("the arguments of {}", class.name()), values(called));
        };
        let is_strict = self.here(steps).is_strict();
        let mut part = |position: usize, hint: Type, absent: Operand| match arguments.get(position) {
            Some(value) => self.typed(value, &hint, is_strict, steps),
            None => absent,
        };
        let has_place = self.is_a(class.name(), WITH_PLACE);
        let previous = if has_place { 5 } else { 2 };
        let message = part(0, Type::Text, Operand::text(""));
        let code = part(1, Type::Int, Operand::int(0));
        if has_place {
            part(2, Type::Int, Operand::NULL);
            part(3, Type::Nullable(Box::new(Type::Text)), Operand::NULL);
            part(4, Type::Nullable(Box::new(Type::Int)), Operand::NULL);
        }
        let previous = part(previous, Type::Nullable(Box::new(Type::Class("Throwable".into()))), Operand::NULL);

        steps.operator(Operator::Throwable, vec![Operand::text(&**class.name()), message, previous, code])
    }

    pub(super) fn destroyed(&self, class: &Class, object: &Operand, steps: &mut Steps<'_>) {
        let reason = format!("the time of the call of {}::{DESTRUCTOR}", class.name());
        match class.method(DESTRUCTOR) {
            Ok(None) => {}
            Ok(Some(method)) => {
                let targets = vec![(class.name().clone(), self.scoped(&method, class.name()))];
                let destructor = steps.emit(Instruction::New(Creation::Method { owner: object.clone(), targets }));
                steps.operator(Operator::Destroy, vec![destructor]);
                steps.unknown("Destruction", reason, Reach::Values(vec![]));
            }
            Err(_) => {
                steps.unknown("Instantiation", reason, Reach::Values(self.values_here(steps)));
            }
        }
    }

    fn has_wrong_default(&self, class: &Class) -> bool {
        class.instance_properties().into_values().any(|property| {
            let (Some(default), Some(hint)) = (property.default, &property.hint) else { return false };
            let value = written(&self.index.typed_value(default, Some(hint), &property.scope));

            value.is_some_and(|value| self.fits(&value, &property.scope.hint(hint)) != Fits::Always)
        })
    }

    fn has_open_value(&self, class: &Class) -> bool {
        let is_open = |value: Value| value.is_open();
        let has_open_default = |property: &Rc<Property>| property.default.is_some_and(|default| is_open(self.index.value(default, &property.scope)));

        class.constants.keys().any(|name| is_open(self.index.constant(class.name(), name))) || class.properties.values().any(has_open_default)
    }

    pub fn empty_object(&self, class: &Class, steps: &mut Steps<'_>) -> Operand {
        let mut fields: Vec<_> = self.fields(class).into_iter().map(|(name, value)| (name, self.literal(&value, steps))).collect();
        if self.is_a(class.name(), "Throwable") {
            let path = self.here(steps).signature.map_or("".into(), |signature| signature.path.clone());
            for (name, value) in &mut fields {
                match &**name {
                    "file" => *value = Operand::text(&*path),
                    "line" => *value = Operand::int(i64::from(steps.line)),
                    _ => {}
                }
            }
        }

        steps.emit(Instruction::New(Creation::Object { class: class.name().clone(), fields }))
    }

    pub fn fields(&self, class: &Class) -> Vec<(Name, Value)> {
        let own = class.instance_properties().into_values().filter(|property| !property.is_virtual);
        let start = own.map(|property| {
            let value = match (property.default, &property.hint) {
                (Some(default), hint) => self.index.typed_value(default, hint.as_ref(), &property.scope),
                (None, None) => Value::Constant(Constant::Null),
                (None, _) => Value::Constant(Constant::Absent),
            };

            (property.name.clone(), value)
        });

        start.collect()
    }
}

pub(super) fn destructor(class: &Class) -> Destructor {
    match class.method(DESTRUCTOR) {
        Ok(None) => Destructor::Absent,
        Ok(Some(_)) => Destructor::Called,
        Err(_) => Destructor::Unknown,
    }
}
