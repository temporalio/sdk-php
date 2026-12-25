use super::model::assert_at_the_end;
use twa_model::sdk::{self, Handler, MessageKind};

fn handlers(kind: &str) -> String {
    format!("[i \\in DOMAIN state.registry.{kind}.handlers |-> state.registry.{kind}.handlers[i].message]")
}

#[test]
fn signal() {
    let body = "Workflow::registerSignal('guest', static function (string $name): void {});";

    assert_at_the_end("register-signal", body, &handlers("signals[\"guest\"]"), "<<[guest |-> <<\"name\">>]>>");
}

#[test]
fn dynamic_signal() {
    let body = "Workflow::registerDynamicSignal(static function (string $name, $arguments): void {});";

    assert_at_the_end("register-dynamic-signal", body, &handlers("dynamicSignal"), "<<[other |-> <<>>]>>");
}

#[test]
fn update() {
    let body = "Workflow::registerUpdate('greet', static function (string $name) { yield Workflow::timer(5); }, static function (string $name): void {});";

    assert_at_the_end("register-update", body, "state.registry.order", "<<\"greet\">>");
}

#[test]
fn dynamic_update() {
    let body = "Workflow::registerDynamicUpdate(static function (string $name, $arguments): void {});";

    assert_at_the_end("register-dynamic-update", body, &handlers("dynamicUpdate"), "<<[other |-> <<>>]>>");
}

#[test]
fn query() {
    let body = "Workflow::registerQuery('guests', static fn(): int => 1);";

    assert_at_the_end("register-query", body, "DOMAIN state.registry.queries", "{\"guests\"}");
}

#[test]
fn dynamic_query() {
    let body = "Workflow::registerDynamicQuery(static fn(string $name, $arguments): int => 1);";

    assert_at_the_end("register-dynamic-query", body, "state.registry.dynamicQuery", "<<>>");
}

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
