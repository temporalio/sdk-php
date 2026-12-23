use crate::support::project;
use twa::{Error, Model, ModelOptions, Project};

const RUN: &str = "To check this code, give the option \"engine\": \"run\".";
const INSTALL: &str = "Run composer install so that vendor/composer/installed.json lists its package, or add its source to autoload in composer.json.";
const RETURN_TYPE: &str = "Write a declared return type in its place, because the tool reads that construct.";

fn check(name: &str, reason: &str, line: u32) {
    check_with(name, &ModelOptions::default(), reason, line, RUN);
}

fn check_with(name: &str, options: &ModelOptions, reason: &str, line: u32, action: &str) {
    let class = format!("App\\Unsupported\\{name}");
    let file = format!("{name}.php");

    let error = Model::convert(&Project::open(&project()).unwrap(), &class, options).err();

    assert_eq!(error, Some(Error::Unsupported { reason: reason.into(), file, line, action: action.into() }));
}

#[test]
fn class_without_source_needs_its_package() {
    check_with("AbsentClassWorkflow", &ModelOptions::default(), "The class Vendor\\Absent\\Helper does not exist", 16, INSTALL);
}

#[test]
fn random_number() {
    check("RandomWorkflow", "Unsupported random_int() outside a side effect", 16);
}

#[test]
fn promise_then_with_activity() {
    check("ThenWorkflow", "Unsupported effect in a condition", 19);
}

#[test]
fn branch_on_a_failure_message() {
    let reason = "The condition uses a value that the model does not know from ActivityFailure->getMessage(): the model does not know the result of the method Temporal\\Exception\\Failure\\ActivityFailure::getMessage()";
    check("FailureMessageWorkflow", reason, 22);
}

#[test]
fn return_type() {
    check("ReturnTypeWorkflow", "Unsupported return of a value that can fail the return type", 19);
}

#[test]
fn argument_type() {
    check("ArgumentTypeWorkflow", "The type int does not accept the type string", 16);
}

#[test]
fn loose_comparison_of_numeric_strings() {
    check("NumericStringWorkflow", "Unsupported loose comparison", 16);
}

#[test]
fn change_in_isset() {
    check("IssetWorkflow", "Unsupported change in isset()", 19);
}

#[test]
fn change_of_a_variable_in_a_later_argument() {
    check("LaterArgumentWorkflow", "Unsupported change of $i in a later argument of max()", 18);
}

#[test]
fn range_of_texts() {
    check("TextRangeWorkflow", "Unsupported argument of range() that is not an integer", 16);
}

#[test]
fn integer_conversion_of_a_text_in_sprintf() {
    check("TextNumberWorkflow", "Unsupported conversion of the type string to an integer", 16);
}

#[test]
fn delegation_to_a_method_that_is_not_a_generator() {
    check("ArrayDelegationWorkflow", "Unsupported yield from a method that is not a generator", 16);
}

#[test]
fn computed_key_in_the_owner_of_an_assigned_property() {
    check("OwnerKeyWorkflow", "Unsupported computed key in the owner of an assigned property", 22);
}

#[test]
fn typed_property_without_a_value_in_a_condition() {
    check("UninitializedConditionWorkflow", "Unsupported read of a typed property without a default value in a condition", 20);
}

#[test]
fn element_of_a_typed_property_without_a_value_in_coalesce() {
    check("UninitializedElementWorkflow", "Unsupported element of a typed property without a default value in isset(), empty() or ??", 18);
}

#[test]
fn nested_element_of_a_typed_property_without_a_value() {
    check("UninitializedNestedWorkflow", "Unsupported write into a nested element of a typed property without a default value", 18);
}

#[test]
fn text_function_with_an_integer() {
    check("TextArgumentWorkflow", "Unsupported argument of trim() that is not a string", 16);
}

#[test]
fn implode_of_objects() {
    check("ObjectImplodeWorkflow", "Unsupported element of the type object in implode()", 16);
}

#[test]
fn append_after_unset() {
    check("AppendAfterUnsetWorkflow", "Unsupported unset of an array element in a workflow that also adds array values without a key", 17);
}

#[test]
fn append_to_a_copy_after_unset() {
    check("CopiedUnsetWorkflow", "Unsupported unset of an array element in a workflow that also adds array values without a key", 17);
}

#[test]
fn change_in_the_target() {
    check("IndexChangeWorkflow", "Unsupported change in the target of an assignment", 18);
}

#[test]
fn property_type() {
    check(
        "PropertyTypeWorkflow",
        "Unsupported assignment of the type string that PHP converts to the type of App\\Unsupported\\PropertyTypeWorkflow::$count",
        16,
    );
}

#[test]
fn comparison_of_exceptions() {
    check("SameExceptionWorkflow", "Unsupported comparison of exceptions", 19);
}

#[test]
fn change_in_the_options() {
    check("OptionsChangeWorkflow", "Unsupported change in a value that the model does not contain", 23);
}

#[test]
fn yield_of_an_unknown_value() {
    check("UnknownYieldWorkflow", "Unsupported yield of a value that the model does not know", 17);
}

#[test]
fn compensation_with_an_unknown_result() {
    check_with(
        "UnknownCompensationWorkflow",
        &ModelOptions::default(),
        "Unsupported value that the model does not know as the result of a closure",
        18,
        RETURN_TYPE,
    );
}

#[test]
fn call_on_an_unknown_value() {
    let reason = "Unsupported call Payments::stub(): the class Acme\\Billing\\Payments has no source in the project";
    check_with("UnknownCallWorkflow", &ModelOptions::default(), reason, 16, INSTALL);
}

#[test]
fn call_on_an_unknown_value_in_a_variable() {
    check("UnknownReceiverWorkflow", "Unsupported call on a value that the model does not know", 18);
}

#[test]
fn call_on_the_result_of_a_function_without_a_source() {
    let reason = "Unsupported call payments(): the project and its installed packages do not define the function payments()";
    check_with("UnknownFunctionCallWorkflow", &ModelOptions::default(), reason, 17, INSTALL);
}

#[test]
fn static_call_with_an_unknown_result() {
    let reason = "Unsupported call Payments::charge(): the class Acme\\Billing\\Payments has no source in the project";
    check_with("UnknownStaticCallWorkflow", &ModelOptions::default(), reason, 16, INSTALL);
}

#[test]
fn unknown_result_of_the_workflow_method() {
    check_with("UnknownResultWorkflow", &ModelOptions::default(), "Unsupported value that the model does not know as the result of a method", 17, RETURN_TYPE);
}

#[test]
fn unknown_result_of_an_update() {
    let options = serde_json::from_str(r#"{"updates": {"charge": [[]]}}"#).unwrap();

    check_with("UnknownUpdateResultWorkflow", &options, "Unsupported value that the model does not know as the result of a method", 28, RETURN_TYPE);
}

#[test]
fn unknown_result_of_a_method_callable() {
    check_with("MethodCallableWorkflow", &ModelOptions::default(), "Unsupported value that the model does not know as the result of a method", 22, RETURN_TYPE);
}

#[test]
fn promise_in_promise_resolve() {
    check("PromiseResolveWorkflow", "Unsupported promise in Promise::resolve()", 18);
}

#[test]
fn promise_in_deferred_resolve() {
    check("DeferredResolveWorkflow", "Unsupported promise in Deferred::resolve()", 19);
}

fn convert_trip(options: &str) -> Option<Error> {
    let options: ModelOptions = serde_json::from_str(options).unwrap();

    Model::convert(&Project::open(&project()).unwrap(), "App\\TripBookingWorkflow", &options).err()
}

#[test]
fn failure_of_an_unknown_operation() {
    let error = convert_trip(r#"{"arguments": ["Anna"], "failures": {"bookTrain": ["full"]}}"#);

    assert_eq!(error, Some(Error::Project("The workflow has no activity or child workflow bookTrain in the option failures. Change or remove bookTrain. Available names: bookFlight, bookHotel, cancelCar, cancelFlight, cancelHotel, reserveCar.".into())));
}

#[test]
fn result_of_an_unknown_operation() {
    let error = convert_trip(r#"{"arguments": ["Anna"], "results": {"bookTrain": ["T1"]}}"#);

    assert_eq!(error, Some(Error::Project("The workflow has no activity or child workflow bookTrain in the option results. Change or remove bookTrain. Available names: bookFlight, bookHotel, cancelCar, cancelFlight, cancelHotel, reserveCar.".into())));
}

#[test]
fn property_with_a_bound() {
    let error = convert_trip(r#"{"arguments": ["Anna"], "maxOperations": 3, "properties": {"Ends": "<>(Status = \"completed\")"}}"#);

    assert_eq!(error, Some(Error::Project("The property Ends does not work with maxOperations. Write it as a rule.".into())));
}

#[test]
fn arguments_without_a_tuple() {
    let error = convert_trip(r#"{"arguments": {}}"#);

    assert_eq!(error, Some(Error::Project("The arguments have no tuple.".into())));
}

#[test]
fn tuple_name_must_be_an_identifier() {
    let error = convert_trip(r#"{"arguments": {"2nd": ["Anna"]}}"#);

    assert_eq!(error, Some(Error::Project("The tuple name 2nd is not an identifier.".into())));
}

fn convert_transfer(options: &str) -> Option<Error> {
    let options: ModelOptions = serde_json::from_str(options).unwrap();

    Model::convert(&Project::open(&project()).unwrap(), "App\\Dto\\DtoWorkflow", &options).err()
}

fn at_transfer(reason: &str, line: u32, action: &str) -> Option<Error> {
    Some(Error::Unsupported { reason: reason.into(), file: "DtoWorkflow.php".into(), line, action: action.into() })
}

#[test]
fn object_argument_that_is_not_an_object() {
    let error = convert_transfer(r#"{"arguments": ["A"]}"#);

    assert_eq!(
        error,
        at_transfer(
            "The JSON value of the argument $transfer is not an object of the class App\\Dto\\Transfer",
            29,
            "Give the option \"arguments\" with a JSON object for the argument $transfer."
        )
    );
}

#[test]
fn object_argument_without_a_property() {
    let error = convert_transfer(r#"{"arguments": [{"account": "A", "amount": 10}]}"#);

    assert_eq!(
        error,
        at_transfer(
            "Unsupported read of the property App\\Dto\\Transfer::$note that the JSON value does not set",
            33,
            "Give the option \"arguments\" with the property note in the JSON object of the argument $transfer, for example {\"note\": <value>}."
        )
    );
}

#[test]
fn nested_object_without_a_property() {
    let error = convert_transfer(r#"{"arguments": [{"account": "A", "amount": 10, "note": {"tags": []}}]}"#);

    assert_eq!(
        error,
        at_transfer(
            "Unsupported read of the property App\\Dto\\Note::$text that the JSON value does not set",
            34,
            "Give the option \"arguments\" with the property text in the JSON object of the property App\\Dto\\Transfer::$note, for example {\"text\": <value>}."
        )
    );
}

#[test]
fn object_argument_with_a_value_of_another_type() {
    let error = convert_transfer(r#"{"arguments": [{"account": "A", "amount": "10", "note": null}]}"#);

    assert_eq!(
        error,
        at_transfer(
            "The property App\\Dto\\Transfer::$amount does not accept the JSON value \"10\"",
            29,
            "Give the option \"arguments\" with a value of the type of App\\Dto\\Transfer::$amount."
        )
    );
}

#[test]
fn object_argument_with_an_unknown_enum_value() {
    let error = convert_transfer(r#"{"arguments": [{"account": "A", "amount": 10, "note": {"text": "B", "priority": "urgent"}}]}"#);

    assert_eq!(
        error,
        at_transfer(
            "The property App\\Dto\\Note::$priority does not accept the JSON value \"urgent\"",
            29,
            "Give the option \"arguments\" with a value of the type of App\\Dto\\Note::$priority."
        )
    );
}

#[test]
fn object_argument_with_a_union_property() {
    let error = convert_transfer(r#"{"arguments": [{"account": "A", "amount": 10, "note": null}], "signals": {"label": [[{"label": 1}]]}}"#);

    assert_eq!(error, at_transfer("Unsupported property App\\Dto\\Labelled::$label of a union type in an argument", 48, RUN));
}

#[test]
fn object_argument_with_a_marshalling_attribute() {
    let error = convert_transfer(r#"{"arguments": [{"account": "A", "amount": 10, "note": null}], "signals": {"mark": [[{"mark": "M"}]]}}"#);

    assert_eq!(error, at_transfer("Unsupported marshalling attribute of the class App\\Dto\\Marked", 51, RUN));
}

#[test]
fn object_argument_of_an_update_validator() {
    let error = convert_transfer(
        r#"{"arguments": [{"account": "A", "amount": 10, "note": null}], "updates": {"set": [[{"account": "A", "amount": 5, "note": null}]]}}"#,
    );

    assert_eq!(error, at_transfer("Unsupported object argument of an update validator", 62, RUN));
}

#[test]
fn assigned_call_on_an_unknown_value() {
    check("UnknownAssignedCallWorkflow", "Unsupported call on a value that the model does not know", 17);
}

#[test]
fn assigned_static_call_with_an_unknown_result() {
    let reason = "Unsupported call Payments::activities(): the class Acme\\Billing\\Payments has no source in the project";
    check_with("UnknownAssignedStaticCallWorkflow", &ModelOptions::default(), reason, 17, INSTALL);
}

#[test]
fn variable_with_stubs_of_different_retry_limits() {
    check("ChangingRetryLimitWorkflow", "Unsupported variable that gets activity stubs with different retry limits", 22);
}

#[test]
fn object_result_that_is_not_an_object() {
    let options: ModelOptions = serde_json::from_str(r#"{"results": {"quote": ["A"]}}"#).unwrap();

    let error = Model::convert(&Project::open(&project()).unwrap(), "App\\Dto\\DtoResultWorkflow", &options).err();

    assert_eq!(
        error,
        Some(Error::Unsupported {
            reason: "The JSON value of the result of quote is not an object of the class App\\Dto\\Transfer".into(),
            file: "DtoResultWorkflow.php".into(),
            line: 26,
            action: "Give the option \"results\" with a JSON object for the result of quote.".into(),
        })
    );
}

#[test]
fn trait_adaptation() {
    let error = Model::convert(&Project::open(&project()).unwrap(), "App\\Unsupported\\TraitAdaptationWorkflow", &ModelOptions::default()).err();

    assert_eq!(
        error,
        Some(Error::Unsupported { reason: "Unsupported trait adaptation".into(), file: "TraitAdaptationWorkflow.php".into(), line: 14, action: RUN.into() })
    );
}

#[test]
fn type_test_of_a_mixed_value() {
    check("MixedTypeTestWorkflow", "Unsupported arguments of is_int()", 16);
}

#[test]
fn function_of_the_namespace_with_the_name_of_a_built_in_function() {
    check("ShadowedFunctionWorkflow", "Unsupported call of the user function App\\Unsupported\\strtolower()", 24);
}

#[test]
fn retry_limit_that_is_not_constant_with_lost_attempts() {
    let options = serde_json::from_str(r#"{"lostAttempts": 1}"#).unwrap();

    let model = Model::convert(&Project::open(&project()).unwrap(), "App\\Unsupported\\UnknownRetryLimitWorkflow", &options).unwrap();

    assert_eq!(
        model.assumptions,
        vec![
            "The tool does not know the retry limit of the activity pay in UnknownRetryLimitWorkflow.php:23. It checks every count of lost attempts that the option lostAttempts permits."
        ]
    );
}

#[test]
fn private_property_with_the_name_of_a_property_of_a_child() {
    let error = Model::convert(&Project::open(&project()).unwrap(), "App\\Unsupported\\PrivateShadowWorkflow", &ModelOptions::default()).err();

    assert_eq!(
        error,
        Some(Error::Unsupported {
            reason: "Unsupported private property with the name of a property of another class of the object".into(),
            file: "PrivateShadowBase.php".into(),
            line: 9,
            action: RUN.into(),
        })
    );
}

#[test]
fn property_hook() {
    check("PropertyHookWorkflow", "Unsupported property hook", 13);
}

#[test]
fn assignment_to_a_readonly_property_outside_the_constructor() {
    check("ReadonlyWriteWorkflow", "Unsupported assignment to a readonly property outside the constructor of its class", 23);
}

#[test]
fn promise_in_an_array_of_data() {
    check_with("HandleInDataWorkflow", &ModelOptions::default(), "Unsupported value that the model does not know as the result of a method", 17, RETURN_TYPE);
}

#[test]
fn named_argument_of_a_built_in_function() {
    check("NamedBuiltInArgumentWorkflow", "Unsupported named argument of a call", 16);
}

#[test]
fn object_in_the_result_of_promise_all() {
    let options = serde_json::from_str(r#"{"results": {"quote": [{"account": "A", "amount": 10, "note": null}]}}"#).unwrap();

    check_with("ObjectInAllWorkflow", &options, "Unsupported object in an array that a promise gives", 28, RUN);
}

#[test]
fn json_value_that_fits_no_member_of_a_union_typed_property() {
    let options: ModelOptions = serde_json::from_str(r#"{"arguments": [{"id": true}]}"#).unwrap();

    let error = Model::convert(&Project::open(&project()).unwrap(), "App\\Dto\\ReferenceWorkflow", &options).err();

    assert_eq!(
        error,
        Some(Error::Unsupported {
            reason: "The property App\\Dto\\Reference::$id does not accept the JSON value true".into(),
            file: "ReferenceWorkflow.php".into(),
            line: 15,
            action: "Give the option \"arguments\" with a value of the type of App\\Dto\\Reference::$id.".into()
        })
    );
}

#[test]
fn start_of_an_untyped_child_workflow_stub() {
    check("UntypedChildStartWorkflow", "Unsupported method start() of the type child workflow stub", 19);
}

#[test]
fn integer_key_in_an_array_with_unpacking() {
    check("SpreadKeyWorkflow", "Unsupported key that is not a text in an array with unpacking", 18);
}

#[test]
fn unpacking_of_a_value_that_can_be_null() {
    check("SpreadNullWorkflow", "Unsupported value that is not an array in array_merge() or in array unpacking", 16);
}

#[test]
fn results_by_the_matcher_key_of_the_operation() {
    let mut options: ModelOptions =
        serde_json::from_str(r#"{"arguments": ["Ann"], "results": {"Old.Child": ["done"]}, "failures": {"Old.Child": ["down"]}}"#).unwrap();
    let convert = |options: &ModelOptions| Model::convert(&Project::open(&project()).unwrap(), "App\\ParentWorkflow", options).err();
    let exact = convert(&options);
    options.matcher_keys = true;

    assert_eq!(
        (exact, convert(&options)),
        (
            Some(Error::Project(
                "The workflow has no activity or child workflow Old.Child in the option results. Change or remove Old.Child. Available names: Child.".into()
            )),
            None
        )
    );
}

#[test]
fn local_activity_with_activity_options() {
    check("LocalWithRemoteOptionsWorkflow", "Unsupported local activity App\\Run\\LocalGreeting with options that are not LocalActivityOptions", 20);
}

#[test]
fn loop_that_never_ends() {
    let action = "The workflow task does not end, because the condition is always true and the body does nothing.";
    check_with("SpinWorkflow", &ModelOptions::default(), "Unsupported loop that never ends", 16, action);
}

#[test]
fn request_under_is_replaying() {
    let action = "The code under Workflow::isReplaying() must have no effect.";
    check_with("ReplayTimerWorkflow", &ModelOptions::default(), "Unsupported effect under Workflow::isReplaying()", 20, action);
}

#[test]
fn is_replaying_in_an_assignment() {
    let reason = "Unsupported Workflow::isReplaying() outside the condition of an if statement, in a place where its value can change what the workflow does";
    check_with("ReplayValueWorkflow", &ModelOptions::default(), reason, 17, "The tool cannot check this construct yet.");
}

#[test]
fn unknown_array_unpacked_into_a_user_method() {
    check("UnpackedHelperWorkflow", "Unsupported argument unpacking", 16);
}

#[test]
fn negation_of_the_smallest_integer() {
    check("NegationWorkflow", "The negation of -9223372036854775808 gives a float in PHP", 14);
}

#[test]
fn break_with_the_level_zero() {
    check("BreakZeroWorkflow", "The level 0 of break or continue is not valid in PHP", 17);
}

#[test]
fn application_failure_without_a_required_argument() {
    check("FailureWithoutTypeWorkflow", "Unsupported ApplicationFailure without the argument type or nonRetryable", 16);
    check("FailureWithTypeWorkflow", "Unsupported ApplicationFailure without the argument type or nonRetryable", 16);
}

#[test]
fn array_shift_without_an_argument() {
    check("ShiftWithoutArgumentWorkflow", "Unsupported arguments of array_shift()", 16);
}

#[test]
fn text_interval_outside_the_range_of_milliseconds() {
    check("TextTimerWorkflow", "The value of the expression is outside the integer range of the model, from -2147483647 to 2147483647", 17);
}

#[test]
fn unknown_value_as_the_result_of_a_method() {
    let reason = "Unsupported value that the model does not know as the result of a method";
    check_with("UnknownPropertyValueWorkflow", &ModelOptions::default(), reason, 20, RETURN_TYPE);
}

#[test]
fn type_error_with_a_boolean_value() {
    check("BoolPropertyWorkflow", "Unsupported assignment of the type bool to the property App\\Unsupported\\BoolPropertyWorkflow::$count of type int", 18);
}

#[test]
fn type_error_of_a_union_type() {
    check(
        "UnionPropertyWorkflow",
        "Unsupported assignment of a value that can fail the union or relative type of App\\Unsupported\\UnionPropertyWorkflow::$code",
        18,
    );
}

#[test]
fn declared_return_class_without_source() {
    let reason = "Unsupported call AbsentBuilderOptions::make(): the method App\\Unsupported\\AbsentBuilderOptions::make() returns Absent\\Package\\ActivityBuilder, a class that has no source in the project";
    check_with("AbsentBuilderWorkflow", &ModelOptions::default(), reason, 17, INSTALL);
}

#[test]
fn returned_value_of_a_method_without_return_type() {
    let reason = "Unsupported call AbsentStepsWorkflow->steps(): the method App\\Unsupported\\AbsentStepsWorkflow::steps() returns the value of AbsentBuilderOptions::make(): the method App\\Unsupported\\AbsentBuilderOptions::make() returns Absent\\Package\\ActivityBuilder, a class that has no source in the project";
    check_with("AbsentStepsWorkflow", &ModelOptions::default(), reason, 17, INSTALL);
}

#[test]
fn foreach_over_an_untyped_activity_result() {
    let reason = "Unsupported foreach over the result of findNodes, which has no declared type";
    check_with(
        "ForeachResultWorkflow",
        &ModelOptions::default(),
        reason,
        20,
        "Declare the return type of the operation, or give the option \"results\" for it.",
    );
}

#[test]
fn foreach_over_an_undefined_function() {
    let reason = "Unsupported foreach over the value of config(): the project and its installed packages do not define the function config(), so the model does not know the count of iterations";
    check_with("ForeachConfigWorkflow", &ModelOptions::default(), reason, 17, "The tool cannot check this construct yet.");
}

#[test]
fn returned_promise_that_gives_an_object() {
    check("ReturnedPromiseWorkflow", "Unsupported return of a promise that gives an object", 24);
}

#[test]
fn returned_scope_that_gives_an_object() {
    check("ReturnedScopeWorkflow", "Unsupported return of a promise that gives an object", 21);
}

#[test]
fn object_from_all_and_then_from_its_member() {
    check("AllThenMemberWorkflow", "Unsupported object in an array that a promise gives", 23);
}

#[test]
fn object_from_a_member_and_then_from_all() {
    check("MemberThenAllWorkflow", "Unsupported object in an array that a promise gives", 25);
}

#[test]
fn object_from_a_side_effect() {
    check("ObjectInSideEffectWorkflow", "Unsupported object as the result of a call", 19);
}

#[test]
fn nexus_endpoint_that_is_not_constant() {
    check_with("NexusStubWorkflow", &ModelOptions::default(), "The Nexus endpoint is not constant", 20, "The tool cannot check this construct yet.");
}

#[test]
fn nexus_stubs_with_different_cancellation_types() {
    check("NexusCancellationWorkflow", "Unsupported cancellation type of a Nexus operation", 29);
}

#[test]
fn activity_stubs_with_different_cancellation_types() {
    check("ActivityCancellationWorkflow", "Unsupported cancellation type of an activity", 26);
}

#[test]
fn return_type_in_a_condition() {
    check("ConditionReturnWorkflow", "Unsupported return of a value that can fail the return type in a condition", 26);
}

#[test]
fn argument_that_can_fail_the_parameter_type() {
    check("ParameterTypeWorkflow", "Unsupported argument that can fail the type of the parameter $value", 18);
}

#[test]
fn typed_constant_with_a_value_of_another_type() {
    check("TypedConstantWorkflow", "Unsupported value of the typed constant App\\Unsupported\\TypedConstantWorkflow::LIMIT that does not fit its type", 18);
}

#[test]
fn increment_of_text() {
    check("TextIncrementWorkflow", "Unsupported increment of a value that is not an int", 19);
}

#[test]
fn search_attributes_that_are_not_a_literal() {
    check("VariableAttributesWorkflow", "Unsupported array of Workflow::upsertSearchAttributes() that is not a literal", 17);
}

#[test]
fn options_from_a_method_of_the_workflow() {
    check("HelperAbandonWorkflow", "Unsupported cancellation type of an activity", 22);
}

#[test]
fn write_into_an_element_of_text() {
    check("TextContainerWorkflow", "Unsupported write into an element of the type string", 18);
}

#[test]
fn count_of_a_value_that_is_not_an_array() {
    check("CountOfNumberWorkflow", "Unsupported argument of count() that is not an array", 18);
}

#[test]
fn absolute_value_of_a_text() {
    check("AbsoluteOfTextWorkflow", "Unsupported argument of abs() that is not an integer", 18);
}

#[test]
fn sum_of_texts() {
    check("SumOfTextsWorkflow", "Unsupported argument of array_sum() that is not an array of integers", 18);
}

fn tail_check(arguments: serde_json::Value, reason: &str) {
    let options: ModelOptions = serde_json::from_value(serde_json::json!({ "arguments": arguments })).unwrap();
    check_with("VariadicTailWorkflow", &options, reason, 14, RUN);
}

#[test]
fn second_variadic_value_of_a_wrong_type() {
    tail_check(serde_json::json!(["Ann", 1, "bad"]), "The type int does not accept the type string at position 3 of the arguments");
}

#[test]
fn variadic_value_of_a_wrong_type_in_a_named_tuple() {
    tail_check(
        serde_json::json!({ "good": ["Ann", 1, 2], "bad": ["Ann", 1, 2, null] }),
        "The type int does not accept the type null at position 4 of the arguments",
    );
}

#[test]
fn variadic_argument_that_can_fail_the_element_type() {
    check("VariadicElementWorkflow", "Unsupported argument that can fail the type of the parameter $values", 18);
}

#[test]
fn this_in_a_static_closure() {
    check("StaticClosureThisWorkflow", "Unsupported $this in a static closure", 18);
}

#[test]
fn unknown_argument_of_a_described_function() {
    check("UntypedLengthWorkflow", "Unsupported argument of strlen() that the model does not know", 21);
}

#[test]
fn command_in_a_method_of_an_unknown_object() {
    let reason = "Unsupported call of App\\Unsupported\\WaitingInput::wait() on an object that the model does not know";
    check("UnknownObjectCommandWorkflow", reason, 33);
}

#[test]
fn method_of_an_object_in_a_variable_that_also_holds_a_stub() {
    check("AmbiguousStubWorkflow", "Unsupported method execute() of the type ambiguous", 27);
}

#[test]
fn method_of_an_object_with_the_name_of_a_method_of_a_promise() {
    check("AmbiguousPromiseWorkflow", "Unsupported method cancel() of the type ambiguous", 27);
}

#[test]
fn command_in_the_text_of_an_object() {
    check("CommandInTextWorkflow", "Unsupported conversion of the type object to a string", 27);
}

#[test]
fn command_in_a_clone_method() {
    check("CloneHookWorkflow", "Unsupported expression", 25);
}

#[test]
fn callable_of_a_built_in_function_with_an_outside_effect() {
    let reason = "Unsupported variable argument of the built-in function register_shutdown_function(), which the model does not know";
    check("CallableOfBuiltInWorkflow", reason, 17);
}

#[test]
fn condition_on_an_unknown_argument() {
    check("UnknownConditionWorkflow", "The condition uses the type opaque", 16);
}

#[test]
fn equality_of_an_unknown_argument() {
    check("UnknownEqualityWorkflow", "The condition uses the type opaque", 16);
}

#[test]
fn await_of_an_unknown_argument() {
    check("UnknownAwaitWorkflow", "The condition uses the type opaque", 17);
}

#[test]
fn workflow_id_from_an_unknown_argument() {
    let action = "The tool cannot check this construct yet.";
    check_with("UnknownWorkflowIdWorkflow", &ModelOptions::default(), "The child workflow ID is not constant", 18, action);
}

#[test]
fn activity_id_from_an_unknown_argument() {
    let action = "The tool cannot check this construct yet.";
    check_with("UnknownActivityIdWorkflow", &ModelOptions::default(), "The activity ID is not constant", 18, action);
}

#[test]
fn unknown_argument_of_a_constructor() {
    check("UnknownConstructorArgumentWorkflow", "The condition uses the type opaque", 28);
}

#[test]
fn unknown_argument_of_a_promoted_constructor_parameter() {
    check("UnknownPromotedArgumentWorkflow", "The condition uses the type opaque", 26);
}

#[test]
fn unknown_argument_of_a_closure() {
    check("UnknownClosureArgumentWorkflow", "The condition uses the type opaque", 16);
}

#[test]
fn unknown_value_in_a_property_of_an_object() {
    check("UnknownObjectPropertyWorkflow", "The condition uses the type opaque", 24);
}

#[test]
fn unknown_value_in_a_property_that_a_getter_returns() {
    let reason = "The condition uses a value that the model does not know from HiddenCount->number(): the method App\\Unsupported\\HiddenCount::number() returns a value that the model does not know";
    check("UnknownGetterWorkflow", reason, 33);
}

#[test]
fn unknown_value_in_a_property_of_the_workflow() {
    check("UnknownOwnPropertyWorkflow", "The condition uses the type opaque", 20);
}

#[test]
fn unknown_value_in_a_property_that_the_code_reads_before_the_write() {
    check("UnknownLaterWriteWorkflow", "The condition uses the type opaque", 23);
}

#[test]
fn unknown_value_in_an_array_property() {
    check("UnknownListElementWorkflow", "The condition uses the type opaque", 20);
}

#[test]
fn property_of_an_unknown_object_that_a_method_returns() {
    let reason = "The condition uses a value that the model does not know from UnknownReturnedObjectWorkflow->count(): the method App\\Unsupported\\UnknownReturnedObjectWorkflow::count() returns a value that the model does not know";
    check("UnknownReturnedObjectWorkflow", reason, 21);
}

#[test]
fn unknown_message_of_an_exception() {
    let reason = "The condition uses a value that the model does not know from RuntimeException->getMessage(): the model does not know the result of the method RuntimeException::getMessage()";
    check("UnknownExceptionMessageWorkflow", reason, 19);
}

#[test]
fn docblock_type_does_not_make_an_unknown_value_known() {
    check("DocumentedUnknownWorkflow", "The condition uses the type opaque", 18);
}

#[test]
fn unknown_text_in_an_integer_parameter() {
    check("OtherNativeTypeWorkflow", "Unsupported argument that can fail the type of the parameter $value", 16);
}

#[test]
fn unknown_value_that_can_be_null_in_a_parameter_without_null() {
    check("NullableUnknownWorkflow", "Unsupported argument that can fail the type of the parameter $value", 16);
}

#[test]
fn yield_of_a_property_of_a_promise() {
    check("YieldedPropertyWorkflow", "Unsupported yield of a value that the model does not know", 19);
}

#[test]
fn command_in_the_text_of_an_unknown_object() {
    check("UnknownObjectTextWorkflow", "Unsupported conversion of the type opaque to a string", 35);
}

#[test]
fn command_in_the_count_of_an_unknown_object() {
    check("UnknownObjectCountWorkflow", "Unsupported argument of count() that is not an array", 35);
}

#[test]
fn condition_on_a_result_without_a_value() {
    let reason = "The condition uses a value that the model does not know from the result of rate, for which the tool has no value";
    check_with("UnvaluedConditionWorkflow", &ModelOptions::default(), reason, 27, "Give the option \"results\" for the operation.");
}

#[test]
fn result_without_a_value_for_one_of_two_calls() {
    let options = serde_json::from_str(r#"{"alternatives": "types"}"#).unwrap();

    let error = Model::convert(&Project::open(&project()).unwrap(), "App\\Unsupported\\UnvaluedSharedNameWorkflow", &options).err();

    assert_eq!(error, Some(Error::Project("Set the results of reading. Give the option \"results\": {\"reading\": [<result>]}.".into())));
}

#[test]
fn isset_of_an_array_with_an_unknown_key() {
    check("UnknownKeyTestWorkflow", "The value is not known", 18);
}

#[test]
fn count_of_an_array_with_an_unknown_key() {
    check(
        "UnknownKeyCountWorkflow",
        "The condition uses a value that the model does not know from count(): a PHP function with a result that the model does not know",
        18,
    );
}

#[test]
fn read_of_an_array_after_a_write_with_an_unknown_key() {
    check("UnknownKeyWriteWorkflow", "The condition uses the type opaque", 19);
}

#[test]
fn read_with_an_unknown_key() {
    check(
        "UnknownKeyReadWorkflow",
        "The condition uses a value that the model does not know from strlen(): a PHP function with a result that the model does not know",
        18,
    );
}

#[test]
fn unset_with_an_unknown_key() {
    check("UnknownKeyUnsetWorkflow", "Unsupported unset of an array element with a key that the model does not know", 17);
}

#[test]
fn absent_key_as_a_typed_argument() {
    check("AbsentKeyArgumentWorkflow", "Unsupported argument that can fail the type of the parameter $size", 18);
}

#[test]
fn absent_key_as_the_message_of_an_exception() {
    check("AbsentKeyMessageWorkflow", "Unsupported argument that can fail the type of the parameter $message", 18);
}

#[test]
fn write_in_a_match_in_a_condition() {
    check("MatchWriteConditionWorkflow", "Unsupported effect in a condition", 19);
}

#[test]
fn write_into_an_element_of_a_mixed_value_in_a_condition() {
    let options = serde_json::from_str(r#"{"arguments": [3]}"#).unwrap();

    check_with("ScalarElementConditionWorkflow", &options, "Unsupported write into an element of a value that can be a scalar in a condition", 18, RUN);
}
