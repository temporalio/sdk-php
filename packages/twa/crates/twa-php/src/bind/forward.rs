use super::call::plain;
use super::target::Target;
use super::{Bind, Steps};
use crate::language::{Operator, Types};
use crate::late::{Called, Callee, ClassReference};
use twa_ir::graph::{Argument, Name, Operand};
use twa_ir::value::Kinds;

const CALL: &str = "__call";
const CALL_STATIC: &str = "__callStatic";

impl Bind<'_> {
    pub(super) fn forwarded(&self, called: &Called, steps: &mut Steps<'_>) -> Option<(Target, Called)> {
        let arguments = plain(&called.arguments)?;
        let (target, name) = match &called.callee {
            Callee::Method { receiver, name } => {
                let name = steps.text(name)?;
                let content = steps.content(receiver);
                let is_known = !content.kinds().has(Kinds::OBJECT | Kinds::FUNCTION) && Types::of(&content).is_only(Types::OBJECT);
                let classes: Vec<_> = self.possible_classes(&content).into_iter().filter(|_| is_known).collect();
                let forward = |class: Name| Some((class.clone(), self.hidden_method(&class, CALL).filter(|_| self.has_no_method(&class, &name, steps))?));
                let targets: Vec<_> = classes.into_iter().map(forward).collect::<Option<_>>()?;
                if targets.is_empty() {
                    return None;
                }

                (Target::Methods { owner: receiver.clone(), targets }, name)
            }
            Callee::ClassMethod { class: ClassReference::Named(class), name } => {
                let name = steps.text(name).filter(|name| self.has_no_method(class, name, steps))?;
                let method = self.project_method(class, CALL_STATIC).filter(|method| method.flags.is_static)?;

                (Target::Value(Operand::Function(self.scoped(&method, class))), name)
            }
            _ => return None,
        };
        let list = steps.operator(Operator::Array, arguments);
        let arguments = vec![Argument::Value(Operand::text(&*name)), Argument::Value(list)];

        Some((target, Called { arguments, places: vec![], fixed: vec![], ..called.clone() }))
    }

    fn has_no_method(&self, class: &str, name: &str, steps: &Steps<'_>) -> bool {
        let Ok(class) = self.index.class(class) else { return false };
        let Ok(method) = class.method(name) else { return false };

        method.is_none_or(|method| !self.is_visible(method.flags.visibility, &method.scope, &self.here(steps)))
    }
}
