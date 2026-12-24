# Development

This document tells how to change `twa` itself. The [README](../README.md) tells how to use it.

## Set up

You need Rust 1.100 or later, PHP 8.2 or later, Composer and `everystate` 0.4.14 or later. Run each command from the
directory of this package.

1. Install the model checker:

   ```bash
   brew install mattzcarey/tap/everystate
   ```

2. Download `rr` and `temporal` into the repository root. The tests of the group `server` start them.

   ```bash
   composer run get:binaries --working-dir=../..
   ```

3. Install the dependencies of the test project:

   ```bash
   composer install --working-dir=tests/php
   ```

4. Build the tool and run the tests. The tests take one to two minutes.

   ```bash
   cargo test
   ```

Do not start a Temporal server or RoadRunner for the tests. The tests start and stop them.

## How the tool works

One check goes through these steps:

1. `src/project/` reads `composer.json` and finds the source of each class. `src/unlisted.rs` finds the classes that
   `composer.json` does not name.
2. `src/parser/` parses the PHP code with Mago and makes the tree of `src/ast/`.
3. `src/types/` finds the type of each expression.
4. `src/compiler/` converts the methods of the workflow to blocks of TLA+. A block ends at a jump, a call, a `yield`, a
   `return` or a `throw`. A construct that the compiler does not know is a refusal with the file and the line.
5. `src/rules/` converts the rules to TLA+ formulas. `src/checks/` gives the standard checks.
6. `src/model/` writes the module and starts `everystate`. Then it converts the answer to verdicts and traces.
7. `src/report.rs` prints the text report.

| File | Content |
|---|---|
| `runtime/PhpValues.tla` | The PHP values and functions: arrays, strings, conversions |
| `runtime/Prelude.php`, `src/prelude.rs` | The PHP code of array functions with a callback, and the calls that go to it |
| `src/api` | The Temporal API. One file for each method that registers a handler or reads the input, and one file for each group: promises, scopes, mutex, options, stubs, current details and the information of the run |
| `src/jump.rs` | The conversion of `goto` to loops |
| `src/format.rs` | The format of `sprintf` |
| `runtime/WorkflowRuntime.tla` | The behaviour of the SDK and of the server: promises, scopes, timers, signals, cancellation |
| `src/run.rs`, `src/host.rs`, `php/worker` | The run engine: the real SDK in a PHP process |
| `src/api/objects/` | One unit for each kind of object: the result type and the translation of its methods |
| `src/api/facade/` | One unit for each method of the `Workflow` facade |
| `src/functions/` | One record for each PHP function that the model describes |
| `src/audit.rs` | The world and the rounds of `audit` |
| `src/lint/`, `src/mago.rs` | The determinism check and its Mago worker |
| `src/lost.rs` | The check for data of a message that the workflow erases before it reads it |
| `src/stale.rs` | The check for data that the workflow reads before a lock and changes under the lock |
| `src/runner/`, `php/src` | The rule files and the PHP classes of the rule language |
| `src/compatible/`, `src/history/` | The comparison of two versions and of a real history |
| `src/sites.rs`, `src/definitions.rs` | The digests of the data that a condition reads. Only `compatible` calculates them |
| `src/lookup.rs` | The memory of the class lookup: one question to the disk for each class name |
| `src/checks/` | One unit for each standard check |
| `src/children.rs`, `src/cache.rs` | The child processes and the result cache |

The determinism check has one file for each reason in `src/lint`, for example `src/lint/wall_clock.rs`. The file holds a
`Rule`: the names that the rule reports and the functions that examine a call. `src/lint/rule.rs` lists the rules.
`src/lint/walk.rs` walks the syntax tree one time, resolves each call and asks the rules. `src/lint/reach.rs` follows the
calls from the handlers.

A standard check has one file in `src/checks`. Its `StandardCheck` gives the name, the PHP assertion, the world that
the check needs, the condition for its existence, the formula and the function that reads a violation in the audit.
`CHECKS` in `src/checks/mod.rs` lists the checks in the order of the report.

A unit in `src/api/facade` holds the name of the method, the text for [model.md](model.md#api), the type of the result and the
translation. `UNITS` in `src/api/facade/mod.rs` lists the units. A test fails when the SDK has a method that is not in this list.

[design.md](design.md) gives the reason for each decision. [model.md](model.md) lists what the model covers.

## Add a construct or repair a defect

The rule that must never break: a verdict must be true. When the tool cannot calculate a value exactly, it is an unknown
value with an assumption, or a refusal. A wrong verdict is worse than a refusal.

1. Read the code of the SDK or the PHP manual. Do not guess the behaviour.
2. Write a small workflow in `tests/php/workflows` that uses the construct.
3. Write a test in `tests/suite/convergence.rs`. It runs each path of the model in the real SDK and compares the commands.
4. Run the test. Make sure that it fails, and that it fails because of the construct:

   ```bash
   cargo test --test suite convergence::money_transfer
   ```

5. Change `src/types/` for the type, `src/compiler/` for the code and `runtime/` for the behaviour.
6. Run the test again. Then change [model.md](model.md) and the test in `tests/suite/unsupported.rs` that asserts the refusal.

## Look into a model

`check` writes the model into the output directory. Read the module there. The names of the blocks contain the PHP line, for
example `greet_57`. Run the checker on the module for the full trace of states:

```bash
cargo run -- check --text tests/php 'App\GreetingWorkflow' target/greeting
everystate target/greeting/GreetingWorkflow.tla
```

To see what the real SDK does with the same workflow, put `{"engine": "run"}` into the options file and run `check` again.
When the two engines disagree, the model is wrong until you prove the opposite.

## Before you finish

```bash
cargo fmt --check
cargo clippy --all-targets
cargo test --no-fail-fast
```

After a change in `src/compiler/`, `src/types/` or `runtime/`, compare more random programs with the real PHP. The usual
run has 200 programs. The test fails for each disagreement and gives the seed.

```bash
TWA_GENERATED=2000 cargo test --test suite generated::
```

Write no comments in the code. Do not add PHPUnit. Write the documents in Simplified Technical English.

## Test groups

- `convergence` finds all paths of a model and repeats them in the real SDK. The commands must be equal.
  For the largest model, it covers each transition instead of each path.
- `conformance` records a run of the SDK and checks it against the model. A damaged run must not pass.
- `server` records runs on a Temporal server with RoadRunner and checks them against the models.
- `properties` checks formulas that hold and formulas that fail.
- `unsupported` checks the errors of the converter.
- `branches` checks the choices on conditions that the model does not know.
- `constructs` finds all paths for each PHP construct and repeats them in the real SDK.
- `combined` checks the choices on the unknown values of these constructs.
- `runner` runs the rule files in `tests/php/rules` and `tests/php/violations` with `twa test`. It compares
  the options, the results and the whole output with the files in `tests/expected`.
- `cases` checks the rules with `given` and the refusals of the cases.
- `standard` checks the standard checks.
- `engines` compares the number of runs and the verdicts of the two engines.
- `refused` checks the run engine on workflows that the converter refuses, and the errors of the run engine.
- `lint` checks the determinism check.
- `history` checks the histories in `tests/histories` with `twa conform`. They come from runs on a Temporal
  server with RoadRunner. Some tests change a history by hand.
- `readme` runs each command of the section `First day` of the README and compares the output.
- `generated` makes random programs and compares the model with the run engine.
