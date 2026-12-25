use super::{Check, Ghost, Kind, Watch};

const GHOST: Ghost = ("uncompensated", "FALSE");

pub(crate) const WATCH: Watch = Watch {
    ghost: GHOST,
    routine: "{closure:Temporal\\Workflow\\Saga::compensate()",
    slot: "i",
    value: "IF {0} \\in {Null, Opaque} THEN {0} = Opaque ELSE {0} > 0",
};

pub(super) fn check() -> Check {
    let formula = "~(IsFinished /\\ state.uncompensated)".into();

    Check { name: "StandardCompensationsAllStart".into(), formula, kind: Kind::Never, reads: None, watches: Some(GHOST), definition: None }
}
