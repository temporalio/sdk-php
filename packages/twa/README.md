# twa

`twa`, the Temporal workflow analyzer, reads a Temporal PHP workflow and examines each possible order of activity
results, failures, signals, updates, timers and cancellations. It tells you which rule of the workflow some order
breaks, and it shows that order step by step.

The tool is a Rust program. It reads the PHP code with the [mago](https://github.com/carthage-software/mago) parser,
converts the workflow to a TLA+ model and gives the model to the
[everystate](https://github.com/mattzcarey/everystate) model checker.

The tool does not need a Temporal server, a worker or a history. The default engine executes no code of the project.

## What it finds

- A run that never finishes.
- A run that finishes while an activity, a child workflow or a handler is still open.
- A timer that no code waits for.
- A compensation that no run starts, or a compensation that hides the original failure.
- A PHP `\Error` in the workflow code, in a signal handler, in an update handler or in a query.
- A state that your own rule forbids, for example "the money left account A and never reached account B".
- Code that gives different results on replay, for example `time()`, `rand()` or a database call.
- A write that erases the data of a signal or an update before the workflow reads it.
- A value that the workflow computes before a lock from data that the locked code changes.
- A new version of a workflow that sends other commands than the old version for the same history.

## Install

1. Install Rust 1.100 or later from [rustup.rs](https://rustup.rs).
2. Install the model checker, version 0.4.14 or later:

   ```bash
   brew install mattzcarey/tap/everystate
   ```

3. Build and install the tool from the directory of this package:

   ```bash
   cargo install --path .
   ```

4. Run `composer install` in your project. The tool reads the sources of the packages in `vendor`.

`replay` and the run engine also need PHP 8.2 or later and `temporal/sdk` 2.22 or later in the project. The other
commands do not load the SDK of the project. The model has the semantics of `temporal/sdk` 2.22. For a workflow with
Nexus operations, the two need a version of `temporal/sdk` with the Nexus API. Version 2.22 does not have it.

## Start with your project

Check all workflows of the project. You write no rule and no option for this command. `path/to/project` is the
directory with `composer.json`. The tool writes its files into the last path. Do not commit that directory.

```bash
twa audit --text path/to/project /tmp/twa
```

Then work on the report from top to bottom, as the next section tells.

## Read the report

A class in the report of `audit` looks like this:

```text
Example\Pending   src/Pending.php   engine: model
  World: start(); send returns 0 or 1 or fails
  Not covered: other int values
  finding: Workflow code uses time() (wall clock) in src/Pending.php:18.
  finding: Workflow code uses Workflow::executeActivity() (dropped promise) in src/Pending.php:24.
  violated      StandardNoOpenOperationAtTheEnd: A run finishes with an open operation.
      In the last state of the trace: finished = true, open operation = true
      1. start()
         -> ExecuteActivity send() at src/Pending.php:24
         -> the workflow returns 1 at src/Pending.php:26
  5 checks hold
```

- `World` is what the tool tried: the arguments, the results, the failures and the messages.
- `Not covered` is what the tool did not try. A verdict says nothing about it.
- `finding` is code that can give a different result on replay. Correct it first: a replay that differs stops the workflow.
- Each numbered line is one workflow task. It gives the events that arrive. The arrows give what the workflow does then,
  with the PHP line. In this example the workflow returns and does not wait for `send`.
- `refused` tells why the tool cannot check the class. The other classes are still checked.

| Verdict | Meaning | What to do |
|---|---|---|
| `holds` | No order of events in the world breaks the check | Nothing |
| `violated` | The trace shows an order of events that breaks the check | Read the trace. Correct the code, or decide that the check does not apply to this workflow |
| `possible` | An order of events breaks the check, but only when data that the tool does not know has a certain value | Read the trace. It names the data. Decide whether that value can occur |
| `undetermined` | A limit stopped the search, or the world is too small | Do what the message says. Usually it names an option for `check` |
| `vacuous` | The condition of your rule never occurs, so the rule examines nothing | Correct the rule or make the world larger |
| `error` | The tool cannot calculate the check | Read the message. It names the value or the line |

| Check | Question |
|---|---|
| `StandardCanFinish` | Can some run finish? |
| `StandardFinishes` | Does each run finish? |
| `StandardNoOpenOperationAtTheEnd` | Is each activity and child workflow closed at the end? An open timer does not count. `lint` reports a timer that no code waits for |
| `StandardHandlersFinishAtTheEnd` | Is each signal handler and update handler done at the end? |
| `StandardNoPhpError` | Is the code free of a PHP `\Error`? |
| `StandardStarts_<name>` | Does some run start the operation `<name>`? |
| `StandardAwaitsAreYielded` | Does some code wait for each `Workflow::await()`? |
| `StandardCompensationsAllStart` | Does each compensation of a `Saga` start when one of them fails? |
| `StandardFinishesAfterCancel` | Does each run finish after a cancellation request? |
| `StandardCleanupRunsAfterCancel` | Can the cleanup after a cancellation start its operations? |

Without `--text` each command prints JSON. The exit codes are the same for all commands: 0 when all checks hold, 1 for a
problem in the code, 2 for an error, 3 for an undetermined check. [docs/usage.md](docs/usage.md#exit-codes) gives the details.

## Work with the tool

| When | Command | What you do |
|---|---|---|
| You write a workflow | `lint`, then `check --text` | Correct each finding and each violation |
| A check needs special results, failures or signals | `check --text` with `options.json` | Describe the world: [docs/usage.md](docs/usage.md) |
| The workflow has a rule of the business, for example "a failed deposit returns the money" | `test --text` | Write the rule as a method of a PHP class: [docs/rule-files.md](docs/rule-files.md) |
| You do not believe a violation | `replay --check <name>` | Run the trace in the real PHP SDK |
| You open a pull request | `audit` and `test` in CI | Stop the merge for exit code 1 or 2 |
| You release a version | `snapshot` | Keep the file with the release |
| You change a workflow that has open runs | `compatible` | Use `Workflow::getVersion()` for each difference |
| A workflow in production did something strange | `conform` | Compare its history with the code |

### Continuous integration

`audit` and `test` need no server and no worker. Exit code 3 is not a defect of the code, so this script lets it pass:

```bash
code=0
twa audit --text . /tmp/twa-audit || code=$?
[ "$code" -eq 0 ] || [ "$code" -eq 3 ]
```

Use the same three lines for `twa test --text . tests/Workflow /tmp/twa-rules`, where `tests/Workflow` is the directory of your rule files.
Refused classes do not change the exit code of `audit`. Look at the last line of the report for their number.

### Release of a new version

1. Save the version that you release:

   ```bash
   twa snapshot path/to/project 'App\OrderWorkflow' OrderWorkflow.json
   ```

2. Before the next release, compare the new code with that file:

   ```bash
   twa compatible --snapshot OrderWorkflow.json path/to/project 'App\OrderWorkflow' /tmp/twa-compatible
   ```

`{"compatible":true,"states":4}` means that open runs continue on the new code. `"compatible":false` gives the first
workflow task that differs, with the old command, the new command and their PHP lines.
[docs/compatibility.md](docs/compatibility.md) also tells how to compare with a Git ref.

### A run in production

```bash
temporal workflow show --workflow-id order-1 --output json > history.json
echo '{}' > options.json
twa conform path/to/project 'App\OrderWorkflow' /tmp/twa-conform options.json history.json
```

`{"conforms":true,"tasks":3}` means that the code can do what the history shows. If not, `message` tells the reason. When it
says that the world does not list a failure or a signal, add it to `options.json` and run the command again.
[docs/history.md](docs/history.md) lists the messages.

### Common problems

| Message | What to do |
|---|---|
| `Run composer install ...` | The source of a package is absent. Install the dependencies of the project |
| `To check this code, give the option "engine": "run".` | Put `{"engine": "run"}` into `options.json` and use `check`. This engine executes the code of the project |
| `Give the option "results" ...` | The tool does not know what an activity returns. Declare its return type, or give the values in `results` |
| `The check stopped at the time limit ...` | Give a larger `seconds`, or a smaller world |
| `The class ... does not exist` | Put the class name in single quotes, so that the shell keeps the backslashes |

## First day

This section shows each command on the test project of this package, with its output.

Run the commands from the directory of this package. `tests/php` is the test project of this package: give the path
of your own Composer project in its place. The tool reads each relative path from the current directory.
Each command exits with 0 when all checks hold, 1 when a check is violated or a finding exists, 2 for an error, and 3
when a check is undetermined or possible. [docs/usage.md](docs/usage.md#exit-codes) gives all exit codes.

1. Look for code that is not deterministic. The output is a JSON list of findings. An empty list means no finding.

   ```bash
   twa lint tests/php 'App\TripBookingWorkflow'
   ```

   ```text
   []
   ```

2. Run the standard checks. They need no rule from you.

   ```bash
   twa check --text tests/php 'App\TripBookingWorkflow' target/trip
   ```

   ```text
   App\TripBookingWorkflow   engine: model
     holds         StandardCanFinish
     holds         StandardFinishes
     holds         StandardNoOpenOperationAtTheEnd
     holds         StandardNoPhpError
     holds         StandardHandlersFinishAtTheEnd
     holds         StandardStarts_reserveCar
     undetermined  StandardStarts_cancelCar: No run starts cancelCar in a world without failures. Give the option "failures", for example {"failures": {"reserveCar": ["failed"], "bookHotel": ["failed"], "bookFlight": ["failed"]}}, or run `twa audit`, which gives a failure to each operation.
         Within the bounds of this run, this part of the rule never becomes true: {"started":"cancelCar"}
     holds         StandardStarts_bookHotel
     undetermined  StandardStarts_cancelHotel: No run starts cancelHotel in a world without failures. Give the option "failures", for example {"failures": {"reserveCar": ["failed"], "bookHotel": ["failed"], "bookFlight": ["failed"]}}, or run `twa audit`, which gives a failure to each operation.
         Within the bounds of this run, this part of the rule never becomes true: {"started":"cancelHotel"}
     holds         StandardStarts_bookFlight
     undetermined  StandardStarts_cancelFlight: No run starts cancelFlight in a world without failures. Give the option "failures", for example {"failures": {"reserveCar": ["failed"], "bookHotel": ["failed"], "bookFlight": ["failed"]}}, or run `twa audit`, which gives a failure to each operation.
         Within the bounds of this run, this part of the rule never becomes true: {"started":"cancelFlight"}
     holds         StandardCompensationsAllStart

   12 checks: 9 hold, 0 violated, 3 undetermined, 0 vacuous, 0 errors
   ```

   Each line is one check with its verdict. `holds` means that the tool found no order of events that breaks the
   check in the world that you gave, with the bounds and the assumptions that the report names. See
   [What a verdict claims](docs/rules.md#what-a-verdict-claims). `violated` shows the order of events that breaks it. A `StandardStarts_<name>` check asks whether some
   run starts the operation: it holds when one run starts it. When it is violated (`No run starts <name>.`), it has no
   order of events to show, because no run starts the operation. `undetermined` means
   that a limit stopped the check or that the world is too small to tell. Here no operation fails, so no compensation
   starts, and the command exits with 3.

3. Describe the world. A file `options.json` tells which operations can fail, which signals can arrive and which
   arguments the workflow gets.

   ```json options.json
   {
       "failures": { "bookFlight": ["full"] },
       "standard": true
   }
   ```

   ```bash
   twa check --text tests/php 'App\TripBookingWorkflow' target/trip options.json
   ```

   ```text
   App\TripBookingWorkflow   engine: model
     holds         StandardCanFinish
     holds         StandardFinishes
     holds         StandardNoOpenOperationAtTheEnd
     holds         StandardNoPhpError
     holds         StandardHandlersFinishAtTheEnd
     holds         StandardStarts_reserveCar
     holds         StandardStarts_cancelCar
     holds         StandardStarts_bookHotel
     holds         StandardStarts_cancelHotel
     holds         StandardStarts_bookFlight
     violated      StandardStarts_cancelFlight: No run starts cancelFlight.
         This part of the rule never becomes true: {"started":"cancelFlight"}
     holds         StandardCompensationsAllStart

   12 checks: 11 hold, 1 violated, 0 undetermined, 0 vacuous, 0 errors
   ```

   The command exits with 1. The violated line means that no run of this world executes the code that starts
   `cancelFlight`: the saga adds this compensation after `bookFlight` succeeds, and no operation after `bookFlight`
   can fail. If a run must be able to start the operation, the code is a defect. If not, the check does not apply to
   this workflow. No option turns off one standard check, so check only your own rules with `"standard": false`.

4. Add a rule of your own. This rule says: when the trip fails, the workflow has started `cancelCar`. A file with
   rules gives no standard checks.

   ```json rule.json
   {
       "failures": { "bookFlight": ["full"] },
       "rules": {
           "CompensatesTheCar": { "always": { "implies": [{ "status": "failed" }, { "started": "cancelCar" }] } }
       }
   }
   ```

   ```bash
   twa check --text tests/php 'App\TripBookingWorkflow' target/trip rule.json
   ```

   ```text
   App\TripBookingWorkflow   engine: model
     holds         CompensatesTheCar

   1 checks: 1 hold, 0 violated, 0 undetermined, 0 vacuous, 0 errors
   ```

5. Replay a trace in the real PHP SDK worker. A rule that a run breaks has a trace. This rule says that the trip never
   fails. `check` without `--text` writes the outcomes as JSON, and `replay --check` takes the outcome of one check.
   `replay` executes the workflow code of the project.

   ```json fails.json
   {
       "failures": { "bookFlight": ["full"] },
       "rules": { "NeverFails": { "never": { "status": "failed" } } }
   }
   ```

   ```bash
   twa check tests/php 'App\TripBookingWorkflow' target/trip fails.json > out.json
   twa replay --check NeverFails tests/php 'App\TripBookingWorkflow' out.json fails.json
   ```

   ```text
   App\TripBookingWorkflow   replay
         1. start("name")
            -> ExecuteActivity reserveCar("name")
            state: {"activities":"Temporal\\Internal\\Workflow\\ActivityProxy"}
         2. the result "reserveCar" of reserveCar
            -> ExecuteActivity bookHotel("name")
            state: {"activities":"Temporal\\Internal\\Workflow\\ActivityProxy"}
         3. the result "bookHotel" of bookHotel
            -> ExecuteActivity bookFlight("name")
            state: {"activities":"Temporal\\Internal\\Workflow\\ActivityProxy"}
         4. the failure "full" of bookFlight
            -> ExecuteActivity cancelCar("reserveCar", "name")
            -> ExecuteActivity cancelHotel("bookHotel", "name")
            state: {"activities":"Temporal\\Internal\\Workflow\\ActivityProxy"}
         5. the result null of cancelCar
            state: {"activities":"Temporal\\Internal\\Workflow\\ActivityProxy"}
         6. the result null of cancelHotel
            -> the workflow fails: full
            state: {"activities":"Temporal\\Internal\\Workflow\\ActivityProxy"}
   status: failed
   ```

6. Check each workflow class of a project with one command. The tool makes a world for each class. This project of
   three classes has one class without a problem, one class with a finding and a violation, and one class that the
   model engine refuses. The command exits with 1.

   ```bash
   twa audit --text tests/php/audit target/audit
   ```

   ```text
   Example\Clean   src/Clean.php   engine: model
     World: start()
     Not covered: nothing
     5 checks hold
   Example\Pending   src/Pending.php   engine: model
     World: start(); send returns 0 or 1 or fails
     Not covered: other int values
     finding: Workflow code uses time() (wall clock) in src/Pending.php:18.
     finding: Workflow code uses Workflow::executeActivity() (dropped promise) in src/Pending.php:24.
     violated      StandardNoOpenOperationAtTheEnd: A run finishes with an open operation.
         In the last state of the trace: finished = true, open operation = true
         1. start()
            -> ExecuteActivity send() at src/Pending.php:24
            -> the workflow returns 1 at src/Pending.php:26
     5 checks hold
   Example\Refused   src/Refused.php   engine: model
     refused: Unsupported variable argument of the built-in function similar_text(), which the model does not know in Refused.php:18. To check this code, give the option "engine": "run".

   3 classes: 2 checked, 1 refused, 2 findings, 1 violated, 0 undetermined
   ```

7. Keep the rules in the project. A rule file is a PHP class with one method for each rule. The tool reads it and does
   not execute it.

   ```bash
   twa test --text tests/php tests/php/rules/TripBookingRulesTest.php target/rules
   ```

   ```text
   ok      App\Rules\TripBookingRulesTest::testFailedTripCancelsTheHotel
   ok      App\Rules\TripBookingRulesTest::testHotelIsCancelledOnlyAfterTheBooking
   ok      App\Rules\TripBookingRulesTest::testFailedFlightLeadsToTheCancelOfTheCar

   3 tests: 3 passed, 0 failed, 0 errors
   ```

## Commands

| Command | Purpose | Document |
|---|---|---|
| `lint` | Find code that is not deterministic | [docs/determinism.md](docs/determinism.md) |
| `check` | Check one workflow class against the standard checks and your rules | [docs/usage.md](docs/usage.md), [docs/rules.md](docs/rules.md) |
| `test` | Run the rule files of a project | [docs/rule-files.md](docs/rule-files.md) |
| `audit` | Check each workflow class of a project | [docs/audit.md](docs/audit.md) |
| `replay` | Show the trace of one outcome again, step by step | [docs/engines.md](docs/engines.md) |
| `snapshot`, `compatible` | Compare the commands of two versions of a workflow | [docs/compatibility.md](docs/compatibility.md) |
| `conform` | Compare a real history with the model | [docs/history.md](docs/history.md) |
| `mago-worker` | Show the findings of `lint` in Mago | [docs/determinism.md](docs/determinism.md) |

## Engines

- The model engine is the default. It executes no code of the project. It converts the PHP code and refuses a
  construct that it does not know. The refusal names the file, the line and what to do.
- The run engine executes the workflow code with the real SDK in a PHP process. It runs only when you give the option
  `"engine": "run"`, or the flag `--run` of `test`. Use it only for code that you trust.

[docs/engines.md](docs/engines.md) describes both engines and the differences between them.

## Limits

- The tool uses at most 1024 MB of memory, the tool process and its model checker processes together. The option
  `memory` changes the budget.
- The model has only integers from -2147483647 to 2147483647 and no floats.
- The model engine takes a float as an unknown value and refuses conditions on the wall clock.
- A verdict is true for the world that the options describe. A failure, a signal or an argument that the world does
  not hold is not examined.

[docs/model.md](docs/model.md) lists what the model covers. [docs/design.md](docs/design.md) gives the reason for each
design decision.

## Development

[docs/development.md](docs/development.md) tells how to run the tests of this package.
