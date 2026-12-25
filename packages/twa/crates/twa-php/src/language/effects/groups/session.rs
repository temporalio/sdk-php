use super::super::class::{
    Class::{NotKnown, Reads},
    INPUT, PURE, RANDOM, SHARED_STATE,
};
use super::super::group::{Group, Rows};
use twa_ir::effect::Read::{Random, SharedState};

pub const GROUP: Group = Group {
    extensions: &["session"],
    functions: Rows {
        other: Some(SHARED_STATE),
        rows: &[
            (RANDOM, &["session_create_id", "sessionhandler::create_sid"]),
            (Reads(&[Random, SharedState]), &["session_regenerate_id"]),
            (INPUT, &["sessionhandler::*"]),
            (
                NotKnown("the class of the object decides"),
                &["sessionhandlerinterface::*", "sessionidinterface::*", "sessionupdatetimestamphandlerinterface::*"],
            ),
        ],
    },
    constants: Rows { other: Some(PURE), rows: &[] },
};
