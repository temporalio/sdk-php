use super::{Method, Unit};
use crate::compiler::WORKFLOW_OBJECT;
use crate::error::Error;
use crate::types::{Kind, Type};

pub const NOW: Unit = Unit {
    method: Method {
        name: "now",
        model: "An object with the time of the workflow task. Each call in one frame gives the same object.",
        sends: false,
        needs_yield: false,
        result: |_, _, _| Ok(Type::opaque("DateTimeInterface")),
    },
    translate: |compiler, _, _, _| Ok(format!("[time |-> {s}.time, frame |-> Len({s}.commands)]", s = compiler.state())),
};

pub const IS_REPLAYING: Unit = Unit {
    method: Method {
        name: "isReplaying",
        model: "`false` in a check. `true` in `compatible`, `conform` and `replay`.",
        sends: false,
        needs_yield: false,
        result: |_, _, _| Ok(Kind::Bool.into()),
    },
    translate: |compiler, _, _, _| Ok(format!("{}.replay", compiler.state())),
};

pub const ALL_HANDLERS_FINISHED: Unit = Unit {
    method: Method {
        name: "allHandlersFinished",
        model: "`true` when no signal handler and no update handler runs.",
        sends: false,
        needs_yield: false,
        result: |_, _, _| Ok(Kind::Bool.into()),
    },
    translate: |compiler, _, _, _| Ok(format!("HandlersFinished({})", compiler.state())),
};

pub const GET_INSTANCE: Unit = Unit {
    method: Method {
        name: "getInstance",
        model: "The object of the workflow class.",
        sends: false,
        needs_yield: false,
        result: |types, call, _| match types.instance.borrow().as_str() {
            "" => Err(Error::at(call.at, "Unsupported call Workflow::getInstance()")),
            class => Ok(Type::of_class(Kind::Object, class)),
        },
    },
    translate: |_, _, _, _| Ok(WORKFLOW_OBJECT.into()),
};
