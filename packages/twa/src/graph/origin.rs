use super::bring::own_parameter;
use super::{CallId, Cause, Graph, Mark, Marks, Reason};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Origin {
    pub call: CallId,
    pub reason: Option<Reason>,
}

pub fn origin(graph: &Graph, marks: &Marks, mut cause: Cause) -> Option<Origin> {
    loop {
        let (call, link, value) = match cause {
            Cause::Infected => return None,
            Cause::Here(call) => {
                let reason = graph.call(call).target.unknown;
                return Some(Origin { call, reason });
            }
            Cause::Called(call, link) => {
                let parameter = own_parameter(link);
                let value = parameter.and_then(|it| graph.call(call).argument(it.position));
                (call, link, value)
            }
            Cause::Given { call, given, .. } => (call, given, None),
        };
        if matches!(link.mark, Mark::Calls(_)) {
            let reason = value.and_then(|value| value.unknown);
            return Some(Origin { call, reason });
        }
        cause = marks.cause(link)?;
    }
}
