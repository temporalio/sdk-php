use super::{findings, found, found_in, system_findings};

#[test]
fn random_value() {
    let workflow = "RandomValueWorkflow";

    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "random_int()", "random value", [18, 17, 304, 314]),
            found(workflow, "uniqid()", "random value", [18, 35, 322, 328]),
            found(workflow, "Ramsey\\Uuid\\Uuid::uuid4()", "random value", [18, 45, 332, 345]),
        ]
    );
    assert_eq!(system_findings("random value"), vec![found("SystemWorkflow", "openssl_random_pseudo_bytes()", "random value", [17, 9, 270, 297])]);
}

#[test]
fn recursion() {
    let workflow = "RecursionWorkflow";

    assert_eq!(
        findings(workflow),
        vec![found_in(workflow, "rand()", "random value", [26, 59, 498, 502], &["App\\Lint\\RecursionWorkflow::even", "App\\Lint\\RecursionWorkflow::odd"])]
    );
}

#[test]
fn closure() {
    let workflow = "ClosureWorkflow";

    assert_eq!(findings(workflow), vec![found(workflow, "mt_rand()", "random value", [18, 70, 382, 389])]);
}

#[test]
fn project_static_methods() {
    let workflow = "ProjectClockWorkflow";

    assert_eq!(findings(workflow), vec![found_in(workflow, "rand()", "random value", [26, 16, 446, 450], &["App\\Lint\\ProjectClockWorkflow::random"])]);
}

#[test]
fn default_randomizer() {
    let workflow = "DefaultRandomizer";
    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "new Random\\Randomizer()", "random value", [16, 10, 250, 274]),
            found(workflow, "new Random\\Randomizer()", "random value", [17, 14, 304, 328])
        ]
    );
}

#[test]
fn random_sources() {
    let workflow = "RandomSources";
    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "password_hash()", "random value", [16, 9, 245, 258]),
            found(workflow, "Symfony\\Component\\Uid\\Ulid::generate()", "wall clock", [18, 9, 337, 376]),
            found(workflow, "sodium_crypto_secretbox_keygen()", "random value", [19, 9, 386, 416]),
            found(workflow, "Symfony\\Component\\Uid\\Uuid::v7()", "wall clock", [20, 9, 428, 461]),
            found(workflow, "new Symfony\\Component\\Uid\\UuidV4()", "random value", [21, 9, 471, 506]),
            found(workflow, "openssl_pkey_new()", "random value", [22, 9, 516, 532])
        ]
    );
}

#[test]
fn workflow_that_the_converter_refuses() {
    let workflow = "DoWhileWorkflow";

    assert_eq!(findings(workflow), vec![found(workflow, "mt_rand()", "random value", [18, 23, 306, 313])]);
}

#[test]
fn namespaced_function_with_a_built_in_name() {
    assert_eq!(findings("Shadow\\ShadowedFunctionWorkflow"), vec![]);
}
