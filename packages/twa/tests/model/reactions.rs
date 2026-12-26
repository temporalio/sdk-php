use crate::given::*;
use twa::model::tree::{Action, Mode, ScopeId, ScopeKind};

#[test]
fn a_reaction_that_nobody_awaits_does_not_keep_its_operation() {
    let with = |kind, last| {
        let scope = Action::Fork {
            scope: ScopeId(0),
            kind,
            body: wait(3, Mode::All, &[0]),
        };
        let body = block([start(2, 0), node(3, scope), last]);
        colours(&workflow(&["print"], body))[0]
    };
    assert_eq!(with(ScopeKind::Reaction, vec![]), "certain");
    assert_eq!(with(ScopeKind::Attached, vec![]), "none");
    assert_eq!(with(ScopeKind::Reaction, wait_for_scope(4, 0)), "none");
}
