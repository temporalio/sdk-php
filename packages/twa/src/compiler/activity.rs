use super::guesses::Missing;
use super::operators::outside_the_range;
use super::{Compiler, NULL, OPAQUE, place, unsupported};
use crate::api::failures::{self};
use crate::api::limits::{Limits, Operation};
use crate::api::{self, retries};
use crate::ast::{Argument, At};
use crate::error::{Action, CANNOT_CHECK, Error, Result};
use crate::routine::{Frame, Place};
use crate::types::{Kind, MIXED_CANCELLATION, OperationId, STANDARD_OBJECT, StubOptions, Type, argument};
use crate::{misuse, tla};
use std::rc::Rc;

pub const OPERATION_ORIGIN: &str = "operation:";
const ACTIVITY_WAITS: i64 = 0;
const ACTIVITY_ABANDONS: i64 = 2;

impl<'a> Compiler<'a> {
    pub(crate) fn call_activity(
        &mut self,
        class: &str,
        name: &str,
        arguments: &[Argument],
        options: &StubOptions,
        frame: &Rc<Frame>,
        at: &At,
    ) -> Result<String> {
        if self.project.has_no_activity(at, class, name)? {
            self.values(arguments, frame)?;
            return self.misuse(misuse::BAD_METHOD_CALL, &misuse::absent_activity(class, name), frame, at);
        }
        let (activity, _, local) = self.project.activity(at, class, name)?;
        if local && !options.local {
            return unsupported(at, format_args!("local activity {class} with options that are not LocalActivityOptions"));
        }
        if !local && options.local {
            return unsupported(at, format_args!("activity {class} without #[LocalActivityInterface] with LocalActivityOptions"));
        }
        let Some(payload) = self.argument_payload(class, name, arguments, frame, at)? else { return Ok(NULL.into()) };
        for argument in arguments {
            let origin = self.origin(&argument.value, &self.types.of(&argument.value, &frame.environment)?);
            self.record_origin(format!("{OPERATION_ORIGIN}{activity}"), origin);
        }

        let kind = self.types.activity_result(at, class, name)?;
        let options = retries::with_attribute(self.project, class, name, options.clone())?;
        self.start_activity(&activity, payload, options, &kind, frame, at)
    }

    pub(crate) fn call_one_of(
        &mut self,
        classes: &[String],
        stub: &Place,
        call: (&str, &[Argument]),
        options: &StubOptions,
        frame: &Rc<Frame>,
        at: &At,
    ) -> Result<String> {
        let [class, others @ ..] = classes else { return Ok(NULL.into()) };
        let (name, arguments) = call;
        if others.is_empty() {
            return self.call_activity(class, name, arguments, options, frame, at);
        }
        let test = format!("{} = {}", self.load(stub), tla::string(class));

        self.choose(
            &test,
            &mut |compiler| compiler.call_activity(class, name, arguments, options, frame, at),
            &mut |compiler| compiler.call_one_of(others, stub, call, options, frame, at),
            frame,
            at,
        )
    }

    pub(crate) fn execute_activity(&mut self, arguments: &[Argument], options: StubOptions, kind: &Type, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let name = self.operation_name(arguments, "name", frame, at)?;
        let payload = self.array_payload(argument(arguments, 1, "args"), frame)?;
        let payload = self.then_evaluate_options(payload, arguments, frame, at)?;
        let payload = self.kept_payload(&name, payload, frame, at)?;

        self.for_each_name(&name, frame, at, &mut |compiler, name| compiler.start_activity(name, payload.clone(), options.clone(), kind, frame, at))
    }

    pub(crate) fn record_results(&mut self, name: &str, kind: &Type, at: &At) -> Result<()> {
        let element = kind.element_or_mixed();
        self.result_sites.push((at.clone(), name.into()));
        if element.class.as_deref() == Some(STANDARD_OBJECT) {
            let action = format!("Declare the return type array for {name}, so that the SDK gives an array");
            return Err(Error::refused(
                at,
                format!("Unsupported result of {name} that the SDK gives as an object of the class stdClass"),
                &Action::Do(&action),
            ));
        }
        self.results.entry(name.into()).or_default().push(element.clone());
        if let (Kind::Enum, Some(class)) = (element.kind, &element.class) {
            let cases = self.project.cases(class)?;
            if let Some(value) = self.types.results(name).iter().find(|value| !cases.contains(value) && !(value.is_null() && element.nullable)) {
                return Err(Error::at(at, format!("The result {value} of {name} is not a case of the enum {class}")));
            }
        }

        Ok(())
    }

    fn start_activity(&mut self, name: &str, payload: String, options: StubOptions, kind: &Type, frame: &Frame, at: &At) -> Result<String> {
        if options.cancellation == Some(ACTIVITY_ABANDONS) && !options.local && !options.mixes_local {
            return api::options::refuse_cancellation(self, "Temporal\\Activity\\ActivityOptions", ACTIVITY_ABANDONS, frame, at);
        }
        self.record_results(name, kind, at)?;
        let limits = self.record_limits(name, if options.local { Operation::Local } else { Operation::Activity }, &options);
        if options.mixes_local {
            return unsupported(at, "variable that gets local and other activity stubs");
        }
        if options.local {
            let place = failures::of_a_local_activity(self, name, at);
            return self.call("localActivity", [("name", tla::string(name)), ("args", payload)].into_iter().chain(place).chain(limits).collect(), frame, at);
        }
        if options.mixes_attempts {
            return unsupported(at, "variable that gets activity stubs with different retry limits");
        }
        let mut limit = String::from("<<>>");
        if options.unknown_attempts && self.types.lost_attempts() > 0 {
            self.chooses = true;
            let missing = Missing { give: "a constant retry limit".into(), site: None };
            let choice = self.choice_place(&format!("the retry limit of {name} permits another attempt"), &missing, at);
            limit = format!("<<[event |-> \"choice\"] @@ {choice}>>");
            self.assume(format!(
                "The tool does not know the retry limit of the activity {name} in {}. It checks every count of lost attempts that the option lostAttempts permits.",
                place(at)
            ));
        }
        let attempts = options.attempts.filter(|attempts| *attempts > 0).unwrap_or(0);
        if tla::outside_the_model(&attempts.into()).is_some() {
            return Err(outside_the_range(at));
        }
        if options.cancellation == Some(MIXED_CANCELLATION) {
            return unsupported(at, "cancellation type of an activity");
        }
        let waits = tla::boolean(options.cancellation == Some(ACTIVITY_WAITS));

        let mut fields = vec![("name", tla::string(name)), ("args", payload), ("wait", waits.into()), ("attempts", attempts.to_string()), ("limit", limit)];
        fields.extend(limits);
        match options.id {
            OperationId::Generated => {}
            OperationId::Explicit(id) => fields.push(("activityId", tla::string(&id))),
            OperationId::Unknown => fields.push(("activityId", self.unknown_id("activity", at))),
            OperationId::Foreign => self.foreign_ids.push(at.clone()),
        }
        self.call("activity", fields, frame, at)
    }

    pub(super) fn unknown_id(&mut self, operation: &str, at: &At) -> String {
        self.replay_errors.push(Error::refused(at, format!("The {operation} ID is not constant"), &CANNOT_CHECK));
        self.assume_unknown(&format!("the {operation} ID"), at);

        OPAQUE.into()
    }

    pub(super) fn record_limits(&mut self, name: &str, operation: Operation, options: &StubOptions) -> Option<(&'static str, String)> {
        let limits = Limits { operation, ..options.limits.clone() };
        let calls = self.limits.entry(name.into()).or_default();
        let index = calls.iter().position(|known| *known == limits).unwrap_or(calls.len());
        if index == calls.len() {
            calls.push(limits);
        }

        (index > 0).then(|| ("limits", index.to_string()))
    }
}
