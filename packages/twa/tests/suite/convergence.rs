use crate::support::everystate::{Graph, State};
use crate::support::{options, replay, specification};
use serde_json::{Value, json};

fn check(class: &str, settings: Value, distinct: usize, paths: usize) {
    compare(class, settings, distinct, paths, Graph::paths);
}

fn check_transitions(class: &str, settings: Value, distinct: usize, paths: usize) {
    compare(class, settings, distinct, paths, Graph::transitions);
}

fn compare(class: &str, settings: Value, distinct: usize, paths: usize, select: fn(&Graph) -> Vec<Vec<&State>>) {
    let options = options(settings);
    let specification = specification(class, &options);
    let report = specification.check();
    assert_eq!(report["status"], "ok", "{report}");

    let graph = specification.graph();
    let selected = select(&graph);
    replay(&selected, class, &options.arguments);

    assert_eq!((&report["distinct"], selected.len()), (&json!(distinct), paths));
}

#[test]
fn sum() {
    check("App\\SumWorkflow", json!({}), 2, 1);
}

#[test]
fn greeting() {
    check("App\\GreetingWorkflow", json!({ "arguments": ["World"] }), 3, 1);
}

#[test]
fn money_transfer() {
    let settings = json!({
        "arguments": ["A", "B", "ref", 10],
        "failures": { "withdraw": ["no money"], "deposit": ["closed"] },
        "cancellable": true,
        "batchSize": 2,
    });

    check("App\\MoneyTransferWorkflow", settings, 13, 10);
}

#[test]
fn operation_that_never_succeeds() {
    let settings = json!({ "arguments": ["A", "B", "ref", 10], "results": { "deposit": [] }, "failures": { "deposit": ["closed"] } });

    check("App\\MoneyTransferWorkflow", settings, 4, 1);
}

#[test]
fn trip_booking() {
    let settings = json!({
        "arguments": ["Anna"],
        "failures": { "bookHotel": ["full"], "bookFlight": ["full"], "cancelCar": ["busy"] },
    });

    check("App\\TripBookingWorkflow", settings, 15, 7);
}

#[test]
fn async_greeting() {
    check("App\\AsyncGreetingWorkflow", json!({ "arguments": ["World"], "failures": { "composeGreeting": ["down"] } }), 44, 31);
}

#[test]
fn signal() {
    let settings = json!({ "signals": { "addName": [["Ann"], ["Bob"]], "exit": [[]] }, "maxMessages": 3, "batchSize": 2 });

    check("App\\SignalWorkflow", settings, 65, 83);
}

#[test]
fn money_batch() {
    let settings = json!({ "arguments": ["bank", 2], "signals": { "withdraw": [["A", "ref-1", 10], ["B", "ref-2", 5]] }, "maxMessages": 2 });

    check("App\\MoneyBatchWorkflow", settings, 36, 12);
}

#[test]
fn subscription() {
    check("App\\SubscriptionWorkflow", json!({ "arguments": ["user"], "cancellable": true, "maxOperations": 9 }), 33, 10);
}

#[test]
fn dynamic_sleep() {
    let settings = json!({ "arguments": [1900000100], "signals": { "updateWakeUpTime": [[1900000200], [1900000300]] }, "maxMessages": 2, "batchSize": 2 });

    check("App\\DynamicSleepWorkflow", settings, 31, 27);
}

#[test]
fn cancellation_scope() {
    let settings = json!({ "arguments": ["World"], "failures": { "composeGreeting": ["down"] } });

    check("App\\CancellationScopeWorkflow", settings, 98, 72);
}

#[test]
fn update() {
    let settings = json!({ "updates": { "add": [[2], [0]] }, "maxMessages": 2, "results": { "price": [3, 5] }, "failures": { "price": ["unknown"] } });

    check("App\\UpdateWorkflow", settings, 872, 2185);
}

#[test]
fn child_workflow() {
    let settings = json!({ "arguments": ["Ann"], "results": { "Child": ["done"] }, "failures": { "Child": ["down"] }, "cancellable": true });

    check("App\\ParentWorkflow", settings, 36, 23);
}

#[test]
fn stub_from_a_static_factory() {
    let settings = json!({ "arguments": ["Ann"], "failures": { "bookHotel": ["full"] } });

    check("App\\StubFactoryWorkflow", settings, 6, 2);
}

#[test]
fn factory_with_a_timer() {
    check("App\\TimedStubFactoryWorkflow", json!({ "arguments": ["Ann"] }), 5, 2);
}

#[test]
fn closure_with_unknown_data() {
    check("App\\Semantics\\FailureMessageClosureWorkflow", json!({ "failures": { "pay": ["declined"] } }), 4, 2);
}

#[test]
fn continue_as_new() {
    check("App\\ContinueAsNewWorkflow", json!({ "arguments": [1, 2] }), 3, 1);
}

#[test]
fn named_arguments() {
    check("App\\ContinueAsNewWorkflow", json!({ "arguments": { "last": [2, 2], "more": [1, 2] } }), 5, 2);
}

#[test]
fn cluster() {
    let settings = json!({
        "signals": { "start": [[]], "shutdown": [[]] },
        "updates": { "assign": [["job-1", 2], ["job-2", 2]] },
        "maxMessages": 3,
        "results": { "find_bad_nodes": [[], ["n1"]] },
        "failures": { "find_bad_nodes": ["down"] },
        "maxOperations": 5
    });

    check_transitions("App\\ClusterWorkflow", settings, 7647, 3912);
}

#[test]
fn php_error() {
    check("App\\Semantics\\PhpErrorWorkflow", json!({}), 2, 1);
}

#[test]
fn empty_any() {
    check("App\\Semantics\\EmptyAnyWorkflow", json!({}), 2, 1);
}

#[test]
fn exception_in_finally() {
    check("App\\Semantics\\FinallyWorkflow", json!({}), 2, 1);
}

#[test]
fn coalesce() {
    check("App\\Semantics\\CoalesceWorkflow", json!({}), 2, 1);
}

#[test]
fn change_in_a_branch() {
    check("App\\Semantics\\BranchWorkflow", json!({}), 2, 1);
}

#[test]
fn closures() {
    check("App\\Semantics\\ClosureWorkflow", json!({}), 2, 1);
}

#[test]
fn closure_arguments() {
    check("App\\Semantics\\ClosureArgumentsWorkflow", json!({}), 2, 1);
}

#[test]
fn array_keys() {
    check("App\\Semantics\\ArrayKeysWorkflow", json!({}), 2, 1);
}

#[test]
fn cancel_reason() {
    check("App\\Semantics\\CancelReasonWorkflow", json!({ "signals": { "stop": [[]] } }), 3, 1);
}

#[test]
fn pending_handler() {
    check("App\\Semantics\\PendingHandlerWorkflow", json!({ "updates": { "prepare": [[]] } }), 4, 1);
}

#[test]
fn await_result() {
    check("App\\Semantics\\AwaitWorkflow", json!({}), 2, 1);
}

#[test]
fn abandoned_child() {
    check("App\\Semantics\\AbandonedChildWorkflow", json!({ "results": { "Child": ["ok"] }, "cancellable": true }), 14, 8);
}

#[test]
fn repeated_child() {
    check("App\\Semantics\\RepeatedChildWorkflow", json!({ "results": { "Child": ["ok"] } }), 5, 2);
}

#[test]
fn duplicate_keys() {
    check("App\\Semantics\\DuplicateKeysWorkflow", json!({ "arguments": ["x"] }), 2, 1);
}

#[test]
fn open_activity() {
    check("App\\Semantics\\OpenActivityWorkflow", json!({}), 2, 1);
}

#[test]
fn running_handler() {
    check("App\\Semantics\\RunningHandlerWorkflow", json!({ "signals": { "start": [[]] } }), 3, 1);
}

#[test]
fn object_arguments() {
    let settings = json!({
        "arguments": {
            "plain": [{ "account": "A", "amount": 10, "note": null }],
            "noted": [{ "account": "A", "amount": 200, "note": { "text": "B", "tags": ["x", "y"], "priority": "high" } }]
        },
        "signals": { "add": [[{ "account": "C", "amount": 150, "note": { "text": "N" } }]] },
    });

    check("App\\Dto\\DtoWorkflow", settings, 14, 5);
}

#[test]
fn object_argument_of_the_initializer() {
    check("App\\Dto\\DtoInitWorkflow", json!({ "arguments": [{ "account": "A", "amount": 10, "note": null }] }), 2, 1);
}

#[test]
fn chained_call_on_a_static_factory() {
    check("App\\ChainedStubFactoryWorkflow", json!({ "arguments": ["Ann"] }), 5, 2);
}

#[test]
fn object_results() {
    let settings = json!({
        "results": { "quote": [{ "account": "A", "amount": 10, "note": null }, { "account": "B", "amount": 200, "note": { "text": "N" } }] },
    });

    check("App\\Dto\\DtoResultWorkflow", settings, 6, 3);
}

#[test]
fn trait_methods() {
    check("App\\TraitWorkflow", json!({ "arguments": ["Ann"], "failures": { "composeGreeting": ["down"] } }), 4, 2);
}

#[test]
fn logger() {
    check("App\\LoggerWorkflow", json!({ "arguments": ["Ann"] }), 3, 1);
}

#[test]
fn array_of_known_data() {
    check("App\\Semantics\\DataArrayWorkflow", json!({}), 3, 1);
}

#[test]
fn constants_of_the_file() {
    check("App\\Semantics\\ConstantWorkflow", json!({}), 4, 1);
}

#[test]
fn do_while() {
    check("App\\Semantics\\DoWhileWorkflow", json!({}), 4, 1);
}

#[test]
fn pure_functions() {
    for (arguments, distinct, paths) in [(json!(["  Ann ", ["x"]]), 4, 1), (json!(["bob", null]), 3, 1), (json!(["Carl", { "size": 9, "0": "y" }]), 3, 1)] {
        check("App\\Semantics\\PureFunctionWorkflow", json!({ "arguments": arguments }), distinct, paths);
    }
}

#[test]
fn object_argument_with_a_list_of_texts() {
    check("App\\Dto\\RouteWorkflow", json!({ "arguments": { "none": [{ "id": "r", "stops": [] }], "two": [{ "id": "r", "stops": ["a", "b"] }] } }), 5, 2);
}

#[test]
fn object_argument_with_a_list_of_arrays_with_named_keys() {
    let lines = json!([{ "name": "a", "units": 1 }, { "name": "b", "units": 2 }]);
    check("App\\Dto\\BasketWorkflow", json!({ "arguments": { "none": [{ "lines": [] }], "two": [{ "lines": lines }] } }), 5, 2);
}

#[test]
fn array_of_an_object_that_a_message_of_a_different_class_fills() {
    check("App\\Dto\\OrderBookWorkflow", json!({ "signals": { "order": [["pen", 2]] }, "maxMessages": 1 }), 3, 1);
}

#[test]
fn array_that_a_message_puts_into_itself() {
    check("App\\Dto\\NestedBookWorkflow", json!({ "signals": { "keep": [[]] }, "maxMessages": 2 }), 4, 1);
}

#[test]
fn object_argument_with_a_mixed_property() {
    check("App\\Dto\\DtoMixedWorkflow", json!({ "arguments": { "text": [{ "value": "x" }], "list": [{ "value": [1, 2] }] } }), 5, 2);
}

#[test]
fn effects_in_the_arguments_of_a_vendor_static_call() {
    check("App\\Semantics\\VendorArgumentWorkflow", json!({}), 3, 1);
}

#[test]
fn receiver_of_a_call_on_a_stub_from_an_own_method() {
    check("App\\Semantics\\ChainedOwnStubWorkflow", json!({}), 5, 2);
}

#[test]
fn receiver_of_a_call_on_a_stub_from_an_own_static_method() {
    check("App\\Semantics\\StaticChainedStubWorkflow", json!({}), 5, 2);
}

#[test]
fn effects_in_the_arguments_of_a_logger_call() {
    check("App\\Semantics\\LoggerIncrementWorkflow", json!({}), 3, 1);
}

#[test]
fn receiver_of_a_logger_call() {
    check("App\\Semantics\\LoggerReceiverWorkflow", json!({}), 2, 1);
}

#[test]
fn logger_of_the_project() {
    check("App\\Semantics\\ProjectLoggerWorkflow", json!({}), 2, 1);
}

#[test]
fn constant_expression_as_a_retry_limit() {
    check("App\\Semantics\\ConstantRetryLimitWorkflow", json!({ "lostAttempts": 1 }), 5, 2);
}

#[test]
fn constant_of_the_class_that_declares_a_property() {
    check("App\\Semantics\\PropertyScopeWorkflow", json!({}), 2, 1);
}

#[test]
fn static_call_on_self_in_a_trait() {
    check("App\\Semantics\\MethodScopeWorkflow", json!({}), 2, 1);
}

#[test]
fn private_method_of_the_class_that_calls_it() {
    check("App\\Semantics\\PrivateMethodWorkflow", json!({ "arguments": ["direct"] }), 2, 1);
}

#[test]
fn private_static_method_with_self() {
    check("App\\Semantics\\PrivateMethodWorkflow", json!({ "arguments": ["static"] }), 2, 1);
}

#[test]
fn private_method_of_the_class_that_uses_a_trait() {
    check("App\\Semantics\\PrivateMethodWorkflow", json!({ "arguments": ["trait"] }), 2, 1);
}

#[test]
fn private_method_in_a_closure() {
    check("App\\Semantics\\PrivateMethodWorkflow", json!({ "arguments": ["closure"] }), 2, 1);
}

#[test]
fn private_method_as_a_callable() {
    check("App\\Semantics\\PrivateMethodWorkflow", json!({ "arguments": ["callable"] }), 2, 1);
}

#[test]
fn private_method_of_a_subclass() {
    check("App\\Semantics\\PrivateMethodWorkflow", json!({ "arguments": ["own"] }), 2, 1);
}

#[test]
fn private_constant_with_self() {
    check("App\\Semantics\\PrivateConstantWorkflow", json!({}), 2, 1);
}

#[test]
fn callable_of_a_parent_in_an_object() {
    check("App\\Semantics\\NamedCallableWorkflow", json!({ "arguments": [true] }), 2, 1);
}

#[test]
fn callable_of_a_parent_in_a_static_method() {
    check("App\\Semantics\\NamedCallableWorkflow", json!({ "arguments": [false] }), 2, 1);
}

#[test]
fn static_constant_as_the_name_of_an_activity() {
    check("App\\Semantics\\StaticConstantWorkflow", json!({}), 3, 1);
}

#[test]
fn static_constant_as_the_name_of_a_registered_signal() {
    check("App\\Semantics\\StaticSignalWorkflow", json!({ "signals": { "child": [[7]] } }), 3, 1);
}

#[test]
fn promoted_property_of_a_parent_constructor() {
    check("App\\Semantics\\PromotedParentWorkflow", json!({}), 2, 1);
}

#[test]
fn property_that_a_parent_method_gives_another_type() {
    check("App\\Semantics\\RetypedParentWorkflow", json!({}), 2, 1);
}

#[test]
fn array_that_another_class_writes_to_a_property() {
    check("App\\Semantics\\OutsideArrayWorkflow", json!({}), 2, 1);
}

#[test]
fn generator_in_the_first_branch() {
    check("App\\Semantics\\GeneratorInBranchesWorkflow", json!({ "arguments": [true] }), 3, 1);
}

#[test]
fn generator_in_the_second_branch() {
    check("App\\Semantics\\GeneratorInBranchesWorkflow", json!({ "arguments": [false] }), 4, 1);
}

#[test]
fn new_generator_in_a_used_variable() {
    check("App\\Semantics\\RenewedGeneratorWorkflow", json!({}), 4, 1);
}

#[test]
fn second_exception_in_nested_generators() {
    check("App\\Semantics\\NestedFailureWorkflow", json!({ "failures": { "ship": ["Declined"] } }), 4, 2);
}

#[test]
fn match_arms_that_are_not_bool() {
    check("App\\Semantics\\MatchArmsWorkflow", json!({}), 2, 1);
}

#[test]
fn method_name_in_another_case() {
    check("App\\Semantics\\MethodCaseWorkflow", json!({}), 2, 1);
}

#[test]
fn constants_of_two_namespaces_in_one_file() {
    check("App\\Semantics\\NamespacedConstantWorkflow", json!({}), 2, 1);
}

#[test]
fn second_define_of_a_constant() {
    check("App\\Semantics\\RepeatedDefineWorkflow", json!({}), 2, 1);
}

#[test]
fn enum_as_an_argument_and_a_result_of_an_activity() {
    let settings = json!({ "results": { "resize": [{ "name": "Large", "value": "l" }, { "name": "Small", "value": "s" }] } });

    check("App\\Semantics\\EnumActivityWorkflow", settings, 5, 2);
}

#[test]
fn private_and_protected_properties_of_an_object_argument() {
    let settings = json!({ "arguments": [{ "shown": "x", "count": 1, "secret": "json", "inner": "json", "token": "json" }] });

    check("App\\Dto\\HiddenWorkflow", settings, 2, 1);
}

#[test]
fn missing_key_of_a_property_that_the_code_does_not_read() {
    check("App\\Dto\\UnsetWorkflow", json!({ "arguments": [{ "shown": "x" }] }), 2, 1);
}

#[test]
fn union_typed_property_of_an_object_argument() {
    check("App\\Dto\\ReferenceWorkflow", json!({ "arguments": [{ "id": "r-1", "flag": [1] }] }), 3, 1);
}

#[test]
fn cases_of_an_enum() {
    check("App\\Semantics\\EnumCasesWorkflow", json!({}), 4, 1);
}

#[test]
fn untyped_child_workflow_stub() {
    let settings = json!({ "arguments": ["Ann"], "results": { "Child": ["done"] }, "failures": { "Child": ["down"] }, "cancellable": true });

    check("App\\UntypedParentWorkflow", settings, 36, 23);
}

#[test]
fn array_unpacking_and_destructuring_of_promise_all() {
    check("App\\Semantics\\SpreadWorkflow", json!({ "results": { "left": [1, 2], "right": [3] } }), 9, 4);
}

#[test]
fn value_of_the_type_mixed_as_a_string() {
    check("App\\Semantics\\MixedTextWorkflow", json!({ "results": { "read": [1, 7] } }), 5, 2);
}

#[test]
fn query_result() {
    let rules = json!({ "Two": { "reachable": { "equals": [{ "query": "count" }, { "value": 2 }] } } });

    check("App\\Query\\CounterWorkflow", json!({ "signals": { "add": [[]] }, "maxMessages": 2, "rules": rules }), 4, 1);
}

#[test]
fn write_in_an_argument_of_an_own_method() {
    check("App\\Semantics\\ChangedArgumentWorkflow", json!({}), 2, 1);
}

#[test]
fn write_in_an_argument_in_a_branch() {
    check("App\\Semantics\\ChangedArgumentInBranchWorkflow", json!({}), 2, 1);
}

#[test]
fn write_in_an_argument_in_a_loop() {
    check("App\\Semantics\\ChangedArgumentInLoopWorkflow", json!({}), 7, 1);
}

#[test]
fn write_in_an_argument_in_a_condition() {
    check("App\\Semantics\\ChangedArgumentInConditionWorkflow", json!({ "signals": { "receive": [[]] }, "maxMessages": 2 }), 4, 1);
}

#[test]
fn write_in_an_argument_beside_an_operation() {
    check("App\\Semantics\\ChangedArgumentAroundOperationWorkflow", json!({}), 4, 1);
}

#[test]
fn write_in_an_argument_in_other_places() {
    check("App\\Semantics\\ChangedArgumentInPlacesWorkflow", json!({}), 3, 1);
}

#[test]
fn try_in_a_closure_in_a_try() {
    check("App\\Semantics\\TryInClosureWorkflow", json!({}), 2, 1);
}

#[test]
fn try_in_a_delegated_generator() {
    check("App\\Semantics\\TryInDelegateWorkflow", json!({ "failures": { "pay": ["declined"] } }), 4, 2);
}

#[test]
fn call_on_null() {
    check("App\\Semantics\\CallOnNullWorkflow", json!({}), 3, 1);
}

#[test]
fn generator_that_a_function_returns() {
    check("App\\Semantics\\ReturnedGeneratorWorkflow", json!({ "arguments": [2], "failures": { "pay": ["declined"] } }), 8, 2);
}

#[test]
fn type_error_in_a_generator_that_the_workflow_method_returns() {
    check("App\\Semantics\\ReturnedGeneratorErrorWorkflow", json!({ "arguments": { "first": [true], "later": [false] } }), 4, 2);
}

#[test]
fn foreach_over_a_generator() {
    check("App\\Semantics\\ListedGeneratorWorkflow", json!({}), 4, 1);
}
