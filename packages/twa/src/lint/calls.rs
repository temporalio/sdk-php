use super::WORKFLOW;
use super::arguments::{Arguments, Supplied, argument, assigned};
use super::body::{Call, Found, Hit, MethodName, Place, Receiver};
use super::file::{Scan, text};
use super::random_value;
use super::rule::{function_reason, static_reason};
use super::unbound_handler;
use crate::php::RANDOM;
use crate::php::facts;
use mago_span::HasSpan;
use mago_syntax::cst;

fn forwarded<'a>(function: &str, list: Option<Arguments<'a>>) -> Option<Arguments<'a>> {
    match (function, list) {
        ("call_user_func", Some(Arguments::List([_, rest @ ..]))) => Some(Arguments::List(rest)),
        ("call_user_func", Some(Arguments::Array([_, rest @ ..]))) => Some(Arguments::Array(rest)),
        ("call_user_func_array", _) => argument(list, 1, b"args").and_then(|args| args.get_array_like_elements()).map(Arguments::Array),
        _ => None,
    }
}

impl<'a> Scan<'a> {
    pub(super) fn function_call(&self, function: &cst::Expression, list: Option<Arguments>, found: &mut Found) {
        let value = assigned(function, found);
        let target = match value {
            cst::Expression::PartialApplication(call) if call.is_first_class_callable() => match call {
                cst::PartialApplication::Function(item) => item.function,
                cst::PartialApplication::Method(item) => return self.method_call(item.object, &item.method, list, found),
                cst::PartialApplication::StaticMethod(item) => {
                    if let (Some((receiver, _)), cst::ClassLikeMemberSelector::Identifier(method)) = (self.class_receiver(item.class), &item.method) {
                        self.static_call(receiver, MethodName::Known(text(method.value)), value, list, found);
                    }
                    return;
                }
            },
            cst::Expression::Array(_) | cst::Expression::LegacyArray(_) => {
                if let Some([cst::ArrayElement::Value(object), cst::ArrayElement::Value(method)]) = value.get_array_like_elements() {
                    let method = self.string(assigned(method.value, found)).unwrap_or_else(|| "*".into());
                    if let Some(class) = self.string(object.value) {
                        self.static_call(Receiver::Class(class), MethodName::Known(method), function, list, found);
                    } else if let Some(receiver) = self.receiver(object.value, found) {
                        found.calls.push(Call::Method { given: Supplied::from_list(list), receiver, name: MethodName::Known(method) });
                    }
                }
                return;
            }
            _ => value,
        };
        let (name, fallback, site) = if let cst::Expression::Identifier(identifier) = target {
            let name = self.class_name(identifier).to_ascii_lowercase();
            let is_local = matches!(identifier, cst::Identifier::Local(_)) && !self.names.is_imported(identifier);
            let fallback = name.rsplit_once('\\').filter(|_| is_local).map(|(_, short)| short.to_string());
            (name, fallback, target)
        } else if let Some(serde_json::Value::Array(items)) = self.constant(target) {
            if let [serde_json::Value::String(class), serde_json::Value::String(method)] = items.as_slice() {
                self.static_call(Receiver::Class(class.clone()), MethodName::Known(method.clone()), function, list, found);
            }
            return;
        } else if let Some(name) = self.string(target) {
            let name = name.trim_start_matches('\\');
            if let Some((class, method)) = name.split_once("::") {
                return self.static_call(Receiver::Class(class.into()), MethodName::Known(method.into()), function, list, found);
            }
            (name.to_ascii_lowercase(), None, function)
        } else {
            if let Some(receiver) = self.receiver(function, found) {
                found.calls.push(Call::Method { given: Supplied::from_list(list), receiver, name: MethodName::Known("__invoke".into()) });
            }
            return;
        };
        self.named_call(name, fallback, self.place(site), list, found);
    }

    fn named_call(&self, name: String, fallback: Option<String>, place: Place, list: Option<Arguments>, found: &mut Found) {
        let builtin = fallback.as_deref().unwrap_or(&name);
        let reason = function_reason(self, found, builtin, list);
        let known = facts(builtin);
        let count = list.map_or(0, |list| list.len());
        let start = found.hits.len();
        for place in known.written(count) {
            if let Some(value) = argument(list, place.position, place.name.as_bytes()) {
                self.write(value, found);
            }
        }
        let before = found.calls.len();
        if builtin == "strval"
            && let Some(value) = argument(list, 0, b"value")
        {
            self.as_string(value, found);
        }
        let callbacks = if known.runs_its_callback_now() { known.callbacks(count) } else { vec![] };
        for value in callbacks.iter().filter_map(|place| argument(list, place.position, place.name.as_bytes())) {
            if known.has_a_list_of_callbacks() {
                for item in value.get_array_like_elements().into_iter().flatten() {
                    if let cst::ArrayElement::KeyValue(item) = item {
                        self.function_call(item.value.unparenthesized(), None, found);
                    }
                }
                continue;
            }
            self.function_call(value, forwarded(builtin, list), found)
        }
        let callbacks = found.calls.split_off(before);
        found.calls.push(Call::Function { given: Supplied::from_list(list), name, fallback, callbacks, writes: found.hits.split_off(start), reason, place });
    }

    pub(super) fn static_call(&self, receiver: Receiver, method: MethodName, site: &impl HasSpan, list: Option<Arguments>, found: &mut Found) {
        if let (Receiver::Class(class), MethodName::Known(method)) = (&receiver, &method)
            && !class.eq_ignore_ascii_case(WORKFLOW)
            && let Some(reason) = static_reason(self, found, class, method, list)
        {
            let hit = Hit { construct: format!("{class}::{method}()"), reason, place: self.place(site) };
            found.calls.push(Call::External { class: class.clone(), hit });
        }
        if let (Receiver::Class(class), MethodName::Known(method)) = (&receiver, &method)
            && class.eq_ignore_ascii_case(WORKFLOW)
        {
            found.calls.extend(unbound_handler::callbacks(self, method, list, found).into_iter().map(Call::Handler));
        }
        found.calls.push(Call::Method { given: Supplied::from_list(list), receiver, name: method });
    }

    pub(super) fn method_call(&self, object: &cst::Expression, method: &cst::ClassLikeMemberSelector, list: Option<Arguments>, found: &mut Found) {
        if let cst::ClassLikeMemberSelector::Identifier(name) = method
            && random_value::uses_default_engine(self, assigned(object, found), &text(name.value))
        {
            self.hit(object, format!("Random\\Randomizer::{}()", text(name.value)), RANDOM, found);
        }
        if self.stub(object, found).is_some() {
            found.calls.push(Call::Effect)
        }
        if let Some(receiver) = self.receiver(object, found) {
            let name = self.method_name(method, found);
            let mut given = Supplied::from_list(list);
            given.case = self.case_name(assigned(object, found));
            found.calls.push(Call::Method { given, receiver, name });
        }
    }

    pub(super) fn as_string(&self, value: &cst::Expression, found: &mut Found) {
        if let Some(receiver) = self.receiver(value, found) {
            found.calls.push(Call::Method { given: Supplied::default(), receiver, name: MethodName::Known("__toString".into()) });
        }
    }
}
