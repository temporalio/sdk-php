use crate::support::server::Server;
use crate::support::{options, specification};
use serde_json::{Value, json};

const CONFORMS: i32 = 0;

fn check(class: &str, name: &str, settings: Value, drive: fn(&Server)) {
    let options = options(settings);
    let server = Server::start(class);
    server.run(name, options.arguments.tuples()[0].1);
    drive(&server);

    let trace = server.trace();

    assert_eq!(specification(class, &options).conform(&trace), CONFORMS);
}

#[test]
fn trip_booking() {
    let settings = json!({
        "arguments": ["Anna"],
        "results": { "reserveCar": ["car-1"], "bookHotel": ["hotel-1"] },
        "failures": { "bookFlight": ["Full: No seats\n\nnonRetryable=true"] },
        "batchSize": 2
    });

    check("App\\TripBookingWorkflow", "TripBooking", settings, |_| {});
}

#[test]
fn signal() {
    let settings = json!({ "signals": { "addName": [["Ann"], ["Bob"]], "exit": [[]] }, "maxMessages": 3, "batchSize": 4 });

    check("App\\SignalWorkflow", "Signal", settings, |server| {
        server.signal("addName", &[json!("Ann")]);
        server.signal("addName", &[json!("Bob")]);
        server.signal("exit", &[]);
    });
}

#[test]
fn signals_of_registered_handlers() {
    let settings = json!({ "signals": { "addName": [["Ann"], ["Bob"]], "exit": [[]] }, "maxMessages": 3, "batchSize": 4 });

    check("App\\Messages\\RegisteredSignalWorkflow", "Signal", settings, |server| {
        server.signal("addName", &[json!("Ann")]);
        server.signal("addName", &[json!("Bob")]);
        server.signal("exit", &[]);
    });
}

#[test]
fn update() {
    let settings = json!({ "updates": { "add": [[2], [0]] }, "maxMessages": 2, "results": { "price": [3, 4] }, "batchSize": 2 });

    check("App\\UpdateWorkflow", "Update", settings, |server| {
        assert!(!server.update("add", &[json!(0)], "update-1"));
        assert!(server.update("add", &[json!(2)], "update-2"));
    });
}

#[test]
fn cancelled_subscription() {
    let settings = json!({ "arguments": ["user"], "cancellable": true, "maxOperations": 9 });

    check("App\\SubscriptionWorkflow", "Subscription", settings, |server| {
        server.wait_for_command("NewTimer");
        server.cancel();
    });
}

#[test]
fn cluster() {
    let settings = json!({
        "signals": { "start": [[]], "shutdown": [[]] },
        "updates": { "assign": [["job-1", 2], ["job-2", 2]] },
        "maxMessages": 4,
        "results": { "find_bad_nodes": [["n1"]] },
        "batchSize": 4
    });

    check("App\\ClusterWorkflow", "Cluster", settings, |server| {
        server.signal("start", &[]);
        assert!(server.update("assign", &[json!("job-1"), json!(2)], "update-2"));
        assert!(!server.update("assign", &[json!("job-2"), json!(2)], "update-3"));
        server.signal("shutdown", &[]);
    });
}
