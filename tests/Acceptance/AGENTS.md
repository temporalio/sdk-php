# Acceptance tests

- Keep the workflow, the activity and the test in one file. The file namespace isolates each feature.
- `Harness` mirrors the scenarios of the `temporalio/features` repository. `Extra` holds the PHP-specific scenarios.
- A test method gets its arguments by injection. `#[Stub('WorkflowType')]` starts a workflow and gives the stub.
