use super::super::target::classes;
use super::super::{Bind, Steps};
use super::receivers::Receiver;
use crate::language::{Function, Types, is_a, is_known_class};
use twa_ir::graph::{Key, Name, Operand, Reach};
use twa_ir::value::{Classes, Content};

const RUN_LATER: [(&str, &str); 4] = [("Traversable", "getIterator"), ("Traversable", "current"), ("Traversable", "valid"), ("Random\\Engine", "generate")];
const CHANGES_THE_PLACE: [&str; 2] = ["next", "rewind"];
const ITERATES: &str = "iterator_";
const FILTER: &str = "filter_var";
const OPTIONS: &[u8] = b"options";

impl Bind<'_> {
    pub(in super::super) fn name_unread_calls(&self, function: Function, receiver: Option<&Operand>, arguments: &[Operand], steps: &mut Steps<'_>) {
        if function.is_of_library() {
            return;
        }
        let mut reasons = vec![];
        for (position, argument) in arguments.iter().enumerate().filter(|_| !function.name().starts_with(ITERATES)) {
            let Some(parameter) = function.parameter(position) else { break };
            let is_taken = |interface: &str| parameter.declared.classes.iter().any(|own| is_a(own, interface));
            let runs = |class: &Name| RUN_LATER.iter().filter(|(above, _)| is_taken(above)).find_map(|(_, method)| self.project_method(class, method));
            reasons.extend(classes_of_project(argument, steps).iter().filter_map(runs));
        }
        let changes_the_place = function.name().split_once("::").is_some_and(|(_, method)| CHANGES_THE_PLACE.contains(&method));
        for receiver in receiver.into_iter().filter(|_| changes_the_place) {
            let runs = |class: &Name| Receiver::of(function).filter(|own| self.is_a(class, own.class)).find_map(|own| self.project_method(class, own.runs));
            reasons.extend(classes_of_project(receiver, steps).iter().filter_map(runs));
        }
        for reason in reasons {
            steps.unknown("Call", format!("{}() runs {}::{}()", self.title(function), reason.scope.class, reason.name), Reach::Nothing);
        }
        if function.name() == FILTER && arguments.get(2).is_some_and(|options| has_text_as_options(&steps.content(options))) {
            steps.unknown("Call", format!("{FILTER}() runs the callback in the options"), Reach::Nothing);
        }
    }
}

fn classes_of_project(operand: &Operand, steps: &Steps<'_>) -> Vec<Name> {
    classes(&steps.content(operand)).into_iter().filter(|class| !is_known_class(class)).collect()
}

fn has_text_as_options(definition: &Content) -> bool {
    let options = definition.array().map(|shape| shape.get(Some(&Key::Text(OPTIONS.into())), &mut vec![]));

    options.is_some_and(|options| Types::of(&options.content).has(Types::TEXT))
}
