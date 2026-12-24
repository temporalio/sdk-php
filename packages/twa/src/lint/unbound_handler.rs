use super::arguments::{Arguments, argument, assigned};
use super::body::{Found, Hit, MethodName, Receiver};
use super::file::Scan;
use super::index::Index;
use crate::error::Result;
use mago_syntax::cst;

const REASON: &str = "The SDK cannot bind a method of another object or of a parent class to the workflow, so each message fails. Give an arrow function, for example fn (string $x) => $this->saga->onCancel($x).";
const INVOKE: &str = "__invoke";

#[derive(Clone)]
pub(super) struct Callback {
    receiver: Receiver,
    method: String,
    hit: Hit,
}

pub(super) fn callbacks(scan: &Scan, name: &str, list: Option<Arguments>, found: &Found) -> Vec<Callback> {
    let parameters: &[(usize, &[u8])] = match name.to_ascii_lowercase().as_str() {
        "registersignal" | "registerquery" => &[(1, b"handler")],
        "registerupdate" => &[(1, b"handler"), (2, b"validator")],
        _ => &[],
    };
    let given = parameters.iter().filter_map(|(index, parameter)| argument(list, *index, parameter));

    given
        .filter_map(|value| {
            let (receiver, method) = method_of(scan, assigned(value, found), found)?;
            Some(Callback { receiver, method, hit: Hit { construct: String::new(), reason: REASON, place: scan.place(value) } })
        })
        .collect()
}

pub(super) fn unbound(index: &mut Index, workflow: &str, receiver: Option<&str>, owner: Option<&str>, callback: &Callback) -> Result<Option<Hit>> {
    let target = index.target(receiver, owner, &callback.receiver, &callback.method)?;
    let Some(owner) = target.and_then(|(_, body)| body.owner.clone()).filter(|owner| !owner.eq_ignore_ascii_case(workflow)) else {
        return Ok(None);
    };

    Ok(Some(Hit { construct: format!("{owner}::{}()", callback.method), ..callback.hit.clone() }))
}

fn method_of(scan: &Scan, value: &cst::Expression, found: &Found) -> Option<(Receiver, String)> {
    let known = |method: &cst::ClassLikeMemberSelector| match scan.method_name(method, found) {
        MethodName::Known(name) if name != "*" => Some(name),
        _ => None,
    };
    let class = |class: &cst::Expression| scan.class_receiver(class).map(|(receiver, _)| receiver).or_else(|| scan.receiver(class, found));
    if let Some(items) = value.get_array_like_elements() {
        let list = Some(Arguments::Array(items));
        return Some((scan.receiver(argument(list, 0, b"")?, found)?, scan.string(argument(list, 1, b"")?)?));
    }
    match value {
        cst::Expression::PartialApplication(cst::PartialApplication::Method(item)) => Some((scan.receiver(item.object, found)?, known(&item.method)?)),
        cst::Expression::PartialApplication(cst::PartialApplication::StaticMethod(item)) => Some((class(item.class)?, known(&item.method)?)),
        _ => Some((scan.receiver(value, found)?, INVOKE.into())),
    }
}
