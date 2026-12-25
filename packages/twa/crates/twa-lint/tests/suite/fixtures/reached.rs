use super::{findings, found, found_in};

#[test]
fn clean_workflow() {
    assert_eq!(findings("CleanWorkflow"), vec![]);
}

#[test]
fn side_effect_closure() {
    assert_eq!(findings("SideEffectWorkflow"), vec![]);
}

#[test]
fn side_effect_arguments() {
    let workflow = "SideEffectArgumentsWorkflow";

    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "time()", "wall clock", [18, 59, 454, 458]),
            found(workflow, "hrtime()", "wall clock", [19, 93, 556, 562]),
            found_in(workflow, "uniqid()", "random value", [24, 17, 645, 651], &["App\\Lint\\SideEffectArgumentsWorkflow::build"]),
        ]
    );
}

#[test]
fn after_return() {
    let workflow = "AfterReturn";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn after_throw() {
    let workflow = "AfterThrow";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn false_branch() {
    let workflow = "FalseBranch";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn unused_local() {
    let workflow = "UnusedLocal";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn unused_property() {
    let workflow = "UnusedProperty";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn effect_property() {
    let workflow = "EffectProperty";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn constant_match() {
    let workflow = "ConstantMatch";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn constant_switch() {
    let workflow = "ConstantSwitch";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn supplied_default() {
    let workflow = "SuppliedDefault";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn switch_fallthrough() {
    let workflow = "SwitchFallthrough";
    assert_eq!(findings(workflow), vec![found(workflow, "time()", "wall clock", [21, 24, 387, 391])]);
}

#[test]
fn named_default() {
    let workflow = "NamedDefault";
    assert_eq!(findings(workflow), vec![found(workflow, "new DateTime()", "wall clock", [20, 47, 444, 459])]);
}

#[test]
fn enum_match() {
    let workflow = "EnumMatch";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn returned_effect() {
    let workflow = "ReturnedEffect";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn nested_match() {
    let workflow = "NestedMatch";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn late_constant() {
    let workflow = "LateConstant";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn enum_method() {
    let workflow = "EnumMethod";
    assert_eq!(findings(workflow), vec![]);
}
