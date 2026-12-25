use super::{Compiler, unsupported};
use crate::api::limits::Operation;
use crate::ast::{Argument, At, Node};
use crate::error::{CANNOT_CHECK, Error, Result};
use crate::routine::Frame;
use crate::types::{Kind, NEXUS_FAILURE, OperationId, StubOptions, Type, argument};
use crate::{misuse, tla};
use std::rc::Rc;

const NEXUS_CANCELLATIONS: [&str; 5] = ["WaitCompleted", "Abandon", "TryCancel", "WaitRequested", "WaitCompleted"];

impl<'a> Compiler<'a> {
    pub(crate) fn execute_nexus(&mut self, arguments: &[Argument], options: StubOptions, kind: &Type, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let name = self.operation_name(arguments, "operation", frame, at)?;
        let inputs = argument(arguments, 1, "args");
        let payload = self.array_payload(inputs, frame)?;
        let payload = self.then_evaluate_options(payload, arguments, frame, at)?;
        let count = match inputs.map(|inputs| &inputs.node) {
            Some(Node::Array(items)) => items.len(),
            _ => 0,
        };

        let payload = self.kept_payload(&name, payload, frame, at)?;

        self.for_each_name(&name, frame, at, &mut |compiler, name| compiler.start_nexus(name, (payload.clone(), count), options.clone(), kind, frame, at))
    }

    pub(crate) fn start_nexus(
        &mut self,
        name: &str,
        (payload, inputs): (String, usize),
        options: StubOptions,
        kind: &Type,
        frame: &Frame,
        at: &At,
    ) -> Result<String> {
        let limits = self.record_limits(name, Operation::Nexus, &options);
        let constant = |id, what: &str| match id {
            OperationId::Explicit(text) => Ok(text),
            OperationId::Generated => Ok(String::new()),
            _ => Err(Error::refused(at, format!("The Nexus {what} is not constant"), &CANNOT_CHECK)),
        };
        let endpoint = constant(options.endpoint, "endpoint")?;
        let service = constant(options.service, "service")?;
        let refusal = if endpoint.is_empty() {
            let owner = if service.is_empty() { "this operation".into() } else { format!("service '{service}'") };
            Some(format!(
                "Nexus stub for {owner} has no endpoint set. Call NexusOperationOptions::withEndpoint('your-endpoint') before passing options to newNexusServiceStub() or newUntypedNexusServiceStub()."
            ))
        } else if service.is_empty() {
            Some("Nexus service is empty; call NexusOperationOptions::withService() or pass a #[Service]-annotated interface to newNexusServiceStub()".into())
        } else if name.is_empty() {
            Some("Nexus operation name must be a non-empty string".into())
        } else {
            (inputs > 1).then(|| format!("A Nexus operation accepts at most one input, {inputs} given."))
        };
        if let Some(message) = refusal {
            return self.misuse(misuse::INVALID_NEXUS_ARGUMENT, &message, frame, at);
        }
        let cancellation = usize::try_from(options.cancellation.unwrap_or(0)).ok().and_then(|value| NEXUS_CANCELLATIONS.get(value));
        let Some(cancellation) = cancellation else { return unsupported(at, "cancellation type of a Nexus operation") };
        let element = kind.element_or_mixed();
        let handle = element.kind == Kind::NexusHandle;
        self.record_results(name, if handle { &element } else { kind }, at)?;
        self.throwable(NEXUS_FAILURE)?;
        let mut operation = vec![
            ("name", tla::string(name)),
            ("args", payload),
            ("endpoint", tla::string(&endpoint)),
            ("service", tla::string(&service)),
            ("cancellation", tla::string(cancellation)),
            ("handle", tla::boolean(handle).into()),
        ];
        operation.extend(limits);

        self.call("nexus", operation, frame, at)
    }
}
