use twa_temporal::sdk::{self, Handler, MessageKind};

#[test]
fn operands_of_a_registered_update() {
    let handler = sdk::method("Temporal\\Workflow::registerUpdate").unwrap().handler;

    assert_eq!(handler, Some(Handler { kind: MessageKind::Update, name: Some(0), closure: 1, validator: Some(2) }));
}

#[test]
fn operands_of_a_registered_dynamic_update() {
    let handler = sdk::method("Temporal\\Workflow::registerDynamicUpdate").unwrap().handler;

    assert_eq!(handler, Some(Handler { kind: MessageKind::Update, name: None, closure: 0, validator: Some(1) }));
}

#[test]
fn operands_of_a_registered_dynamic_signal() {
    let handler = sdk::method("Temporal\\Workflow::registerDynamicSignal").unwrap().handler;

    assert_eq!(handler, Some(Handler { kind: MessageKind::Signal, name: None, closure: 0, validator: None }));
}
