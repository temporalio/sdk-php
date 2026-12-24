# Development

This document tells how to change `twa` itself. The [README](../README.md) tells how to use it.

## Set up

You need Rust 1.100 or later and `everystate` 0.4.14 or later. The tests also need PHP 8.2 or later and Composer, see
[The oracle](#the-oracle). Run each command from the directory of this package.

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
| `src/check.rs`, `src/state.rs` | The check of one class, and the state that a rule reads |
| `src/api/objects/` | One unit for each kind of object: the result type and the translation of its methods |
| `src/api/facade/` | One unit for each method of the `Workflow` facade |
| `src/functions/` | One record for each PHP function that the model describes |
| `src/audit.rs` | The world and the rounds of `audit` |
| `build.rs`, `build` | The table of the PHP functions and classes. The build makes it from the stubs of the crate `mago-prelude` |
| `src/php` | The facts about one PHP function or class: the table, and the lists for the facts that the table does not have |
| `src/lint/`, `src/mago.rs` | The determinism check and its Mago worker |
| `src/lint/lost_message.rs` | The check for data of a message that the workflow erases before it reads it |
| `src/lint/stale_lock.rs` | The check for data that the workflow reads before a lock and changes under the lock |
| `src/runner/` | The rule files |
| `src/compatible/`, `src/history/` | The comparison of two versions and of a real history |
| `src/sites.rs`, `src/definitions.rs` | The digests of the data that a condition reads. Only `compatible` calculates them |
| `src/lookup.rs` | The memory of the class lookup: one question to the disk for each class name |
| `src/checks/` | One unit for each standard check |
| `src/children.rs`, `src/cache.rs` | The child processes and the result cache |

The determinism check gets the reason for a PHP function from `src/php/effects.rs`. A reason that also needs the
arguments, a class or a variable has a file in `src/lint`, for example `src/lint/wall_clock.rs`. The file holds a `Rule`:
the names that the rule reports and the functions that examine a call. `src/lint/rule.rs` lists the rules.
`src/lint/walk.rs` walks the syntax tree one time, resolves each call and asks the rules. `src/lint/reach.rs` follows the
calls from the handlers.

A standard check has one file in `src/checks`. Its `StandardCheck` gives the name, the PHP assertion, the world that
the check needs, the condition for its existence, the formula and the function that reads a violation in the audit.
`CHECKS` in `src/checks/mod.rs` lists the checks in the order of the report.

A unit in `src/api/facade` holds the name of the method, the text for [model.md](model.md#api), the type of the result and the
translation. `UNITS` in `src/api/facade/mod.rs` lists the units. A test fails when the SDK has a method that is not in this list.

[design.md](design.md) gives the reason for each decision. [model.md](model.md) lists what the model covers.

## The oracle

PHP is necessary only for the tests. The tool never starts it. `tests/oracle` runs a workflow in the real PHP SDK worker
without a server. The tests compare its commands, states and verdicts with the model. This comparison is the proof that
the model does what the SDK does.

- `run.rs` gives each sequence of event batches to the worker and examines the state after each workflow task.
- `host.rs` plays the server and the RoadRunner plugin. `worker.php` and `FrameReader.php` are the PHP side.
- The Cargo feature `oracle` adds these files to the library. `cargo test` turns the feature on. `cargo build` and
  `cargo install` do not, so the binary does not contain them.
- The oracle needs `temporal/sdk` 2.22 or later in the `vendor` of the test project.
- When the model and the oracle disagree, the model is wrong until you prove the opposite. Never change a class of the
  SDK in the worker.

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

To see what the real SDK does with the same workflow, write a test in `tests/suite/engines.rs` with `compare()`. It checks
the workflow in the model and in the oracle.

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
- `engines` compares the number of runs and the verdicts of the model and of the oracle.
- `refused` checks the oracle on workflows that the converter refuses, and the errors of the oracle.
- `lint` checks the determinism check.
- `history` checks the histories in `tests/histories` with `twa conform`. They come from runs on a Temporal
  server with RoadRunner. Some tests change a history by hand.
- `readme` runs each command of the section `First day` of the README and compares the output.
- `generated` makes random programs and compares the model with the real PHP.
- `programs` checks that the source of the tool starts no PHP and that the oracle is not a default feature.
