use super::builder::Builder;
use twa_ir::graph::{Argument, End, Operand};
use twa_php::declaration::{ClassKind, Type};
use twa_php::index::class::{Class, Method};
use twa_php::index::source::Origin;
use twa_php::language::Operator;

const DEEPEST: usize = 8;

impl Builder<'_, '_> {
    pub fn arguments(&mut self, method: &Method) -> Vec<Argument> {
        let parameters: Vec<_> = method.signature.parameters.iter().map(|parameter| (self.parameter(&parameter.name), &parameter.hint)).collect();
        let mut arguments = vec![];
        for (value, hint) in parameters {
            let hint = hint.as_ref().map(|hint| method.scope.hint(hint));
            arguments.push(Argument::Value(self.placed(value, hint.as_ref(), 0)));
        }

        arguments
    }

    fn placed(&mut self, value: Operand, hint: Option<&Type>, depth: usize) -> Operand {
        let (class, is_nullable) = match hint {
            Some(Type::Class(class)) => (class, false),
            Some(Type::Nullable(inner)) => match &**inner {
                Type::Class(class) => (class, true),
                _ => return value,
            },
            _ => return value,
        };
        let index = self.bind.index;
        let is_own = |class: &Class| index.unit_of(class).is_some_and(|unit| unit.origin == Origin::Project);
        let is_concrete = |class: &Class| class.declaration.kind == ClassKind::Class && !class.declaration.flags.is_abstract;
        let Some(class) = index.class(class).ok().filter(|class| depth < DEEPEST && is_own(class) && is_concrete(class)) else { return value };
        if !is_nullable {
            return self.object_of(&value, &class, depth);
        }
        let slot = self.slot("given");
        self.store(slot, value.clone());
        let condition = self.compute(Operator::IsNull.row(), vec![value.clone()]);
        let test = self.close(End::Exit(Operand::ABSENT));
        let object = self.object_of(&value, &class, depth);
        self.store(slot, object);
        let last = self.next();
        self.close(End::Jump(last + 1));
        self.end(test, End::Branch { condition, then: last + 1, otherwise: test + 1 });

        Operand::Slot(slot)
    }

    fn object_of(&mut self, value: &Operand, class: &Class, depth: usize) -> Operand {
        let mut fields = vec![];
        for property in class.properties.values().filter(|property| !property.flags.is_static) {
            let hint = property.hint.as_ref().map(|hint| property.scope.hint(hint));
            let field = self.field(value, &property.name);
            fields.push((property.name.clone(), self.placed(field, hint.as_ref(), depth + 1)));
        }

        self.create(class.name(), fields)
    }
}
