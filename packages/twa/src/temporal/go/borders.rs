const SDK: &str = "go.temporal.io/sdk/";
const OTHER_MODULES: &str = "contrib/";
const RUNTIME: &str = "runtime";

pub const VARIABLES: [&str; 6] = [
    "os.Args",
    "os.Stdin",
    "os.Stdout",
    "os.Stderr",
    "crypto/rand.Reader",
    "math/rand/v2.globalRand",
];

const DOES_NOT_RUN: &[&str] = &[
    "go.temporal.io/sdk/workflow.SideEffect",
    "go.temporal.io/sdk/workflow.SideEffectWithOptions",
    "go.temporal.io/sdk/workflow.MutableSideEffect",
    "go.temporal.io/sdk/workflow.MutableSideEffectWithOptions",
    "go.temporal.io/sdk/workflow.ExecuteActivity",
    "go.temporal.io/sdk/workflow.ExecuteLocalActivity",
    "go.temporal.io/sdk/workflow.ExecuteChildWorkflow",
    "go.temporal.io/sdk/workflow.NewContinueAsNewError",
    "go.temporal.io/sdk/workflow.NewContinueAsNewErrorWithOptions",
    "go.temporal.io/sdk/workflow.SignalWithStartWorkflow",
    "runtime.AddCleanup",
    "runtime.SetFinalizer",
    "slices.Sorted",
    "slices.SortedFunc",
    "slices.SortedStableFunc",
];

pub fn is_closed(package: &str) -> bool {
    let in_the_sdk = package.strip_prefix(SDK);
    package == RUNTIME || in_the_sdk.is_some_and(|path| !path.starts_with(OTHER_MODULES))
}

pub fn does_not_run(function: &str) -> bool {
    DOES_NOT_RUN.contains(&function)
}
