use super::target::classes;
use super::{Bind, Steps};
use crate::language::{Function, Parameter, Types, is_a, is_known_class};
use twa_ir::graph::{Key, Name, Operand, Reach};
use twa_ir::value::{Classes, Content};

const RUN_FOR_A_PARAMETER: [(&str, &str); 5] =
    [("Countable", "count"), ("Traversable", "getIterator"), ("Traversable", "current"), ("Traversable", "valid"), ("Random\\Engine", "generate")];
const RUN_FOR_A_FUNCTION: [(&str, &str); 5] =
    [("json_encode", "jsonSerialize"), ("serialize", "__serialize"), ("serialize", "__sleep"), ("sprintf", "__toString"), ("strval", "__toString")];
const RUN_FOR_A_RECEIVER: [(&str, &str); 4] =
    [("FilterIterator", "accept"), ("SplHeap", "compare"), ("SplObjectStorage", "getHash"), ("SplPriorityQueue", "compare")];
const RUN_FOR_A_TEXT: &str = "__toString";
const FILTER: &str = "filter_var";
const OPTIONS: &[u8] = b"options";

impl Bind<'_> {
    pub(super) fn name_hidden_calls(&self, function: Function, receiver: Option<&Operand>, arguments: &[Operand], steps: &mut Steps<'_>) {
        if function.is_of_library() {
            return;
        }
        let mut reasons = vec![];
        for (position, argument) in arguments.iter().enumerate() {
            let Some(parameter) = function.parameter(position) else { break };
            let run = |class: &Name| self.method_for_an_argument(function, parameter, class);
            reasons.extend(classes_of_project(argument, steps).iter().filter_map(run));
        }
        let overridden =
            |class: &Name| RUN_FOR_A_RECEIVER.iter().find_map(|(above, method)| self.is_a(class, above).then(|| self.hidden_method(class, method))?);
        reasons.extend(receiver.iter().flat_map(|receiver| classes_of_project(receiver, steps)).filter_map(|class| overridden(&class)));
        if function.name() == FILTER && arguments.get(2).is_some_and(|options| has_text_as_options(&steps.content(options))) {
            reasons.push("the callback in the options".into());
        }
        for reason in reasons {
            steps.unknown("Call", format!("{}() runs {reason}", self.title(function)), Reach::Nothing);
        }
    }

    fn method_for_an_argument(&self, function: Function, parameter: &Parameter, class: &Name) -> Option<String> {
        let declared = &parameter.declared;
        let is_taken = |interface: &str| declared.classes.iter().any(|own| is_a(own, interface));
        let first = |all: &[(&str, &str)], is_fitting: &dyn Fn(&str) -> bool| {
            all.iter().filter(|(of, _)| is_fitting(of)).find_map(|(_, method)| self.hidden_method(class, method))
        };
        let as_text = || (declared.types.has(Types::TEXT) && !declared.types.has(Types::OBJECT)).then(|| self.hidden_method(class, RUN_FOR_A_TEXT))?;

        first(&RUN_FOR_A_PARAMETER, &is_taken).or_else(|| first(&RUN_FOR_A_FUNCTION, &|name| name == function.name())).or_else(as_text)
    }

    fn hidden_method(&self, class: &str, method: &str) -> Option<String> {
        let found = self.index.class(class).ok()?.method(method).ok()??;

        (!is_known_class(&found.scope.class)).then(|| format!("{}::{}()", found.scope.class, found.name))
    }
}

fn classes_of_project(operand: &Operand, steps: &Steps<'_>) -> Vec<Name> {
    classes(&steps.content(operand)).into_iter().filter(|class| !is_known_class(class)).collect()
}

fn has_text_as_options(definition: &Content) -> bool {
    let options = definition.array().map(|shape| shape.get(Some(&Key::Text(OPTIONS.into())), &mut vec![]));

    options.is_some_and(|options| Types::of(&options.content).has(Types::TEXT))
}
