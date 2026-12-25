use crate::sdk::effects::{anything, instance};
use crate::sdk::method::{Form, Method};
use twa_ir::effect::Effect;
use twa_ir::graph::Constant;
use twa_ir::value::Content;

pub(in crate::sdk) const WAITS: &str = "cancellation that waits";
pub(in crate::sdk) const ATTEMPTS: &str = "largest number of attempts";
pub(in crate::sdk) const NO_LIMIT: &str = "no limit of attempts";
pub(in crate::sdk) const NEXUS_CANCELLATION: &str = "cancellation of a Nexus operation";
pub(in crate::sdk) const SERVICE: &str = "service of a Nexus stub";

pub const DIFF: Method =
    Method::new("Temporal\\Internal\\Support\\Diff::__construct", |_| instance("Temporal\\Internal\\Support\\Diff"), Form::Value(|_| "Null".into()));

pub const NO_LIMIT_ROW: Method = Method::new(NO_LIMIT, |_| anything(), Form::Value(|_| "<<>>".into()));

pub const WAITS_ROW: Method = Method {
    fold: Some(|constants| Some(Constant::Bool(constants == [Constant::Int(0)]))),
    ..Method::new(WAITS, |_| Effect::pure(Content::bool()), Form::Value(|given| format!("({} = 0)", given.operand(0))))
};

pub const ATTEMPTS_ROW: Method = Method {
    fold: Some(|constants| {
        let known = constants.iter().find_map(|constant| if let Constant::Int(count @ 1..) = constant { Some(*count) } else { None });

        Some(Constant::Int(known.unwrap_or(0)))
    }),
    ..Method::new(ATTEMPTS, |_| anything(), Form::Value(|given| format!("LargestCount({}, {})", given.operand(0), given.operand(1))))
};

pub const NEXUS_CANCELLATION_ROW: Method = Method {
    fold: Some(|constants| match constants {
        [Constant::Text(name)] if &**name != b"Unspecified" => Some(Constant::Text(name.clone())),
        _ => Some(Constant::text("WaitCompleted")),
    }),
    ..Method::new(NEXUS_CANCELLATION, |_| anything(), Form::Value(|given| format!("NexusCancellation({})", given.operand(0))))
};

pub const SERVICE_ROW: Method = Method {
    fold: Some(|constants| {
        let given = constants.iter().find(|constant| matches!(constant, Constant::Text(name) if !name.is_empty()));

        given.cloned()
    }),
    ..Method::new(SERVICE, |_| anything(), Form::Value(|given| format!("NexusService({}, {})", given.operand(0), given.operand(1))))
};
