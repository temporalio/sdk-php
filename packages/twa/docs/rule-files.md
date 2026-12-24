# Rule files

A rule file is a plain PHP class. It extends no class and uses no trait. `twa test` reads it with the Mago parser
and starts no PHP. `php/` declares the classes of the rule language for the IDE and the static analysers: `World`,
`Activity`, `Message`, `Update`, `Value`, `Expression` and `Run`. Nothing executes these classes.

### World

A `World` describes all the alternatives of one workflow: the argument tuples, the results, the failures, the signals,
the updates, the cancellation and the bounds. A `World` is immutable. Each method gives a new `World`.

```php
use App\MoneyTransferWorkflow;
use Temporal\Twa\Activity;
use Temporal\Twa\Run;
use Temporal\Twa\World;

final class MoneyTransferRulesTest
{
    private static function world(): World
    {
        return World::of(MoneyTransferWorkflow::class)
            ->withArguments('small', 'A', 'B', 'ref', 10)
            ->withArguments('large', 'A', 'B', 'ref', 1000000)
            ->withFailures('withdraw', 'no funds')
            ->withFailures('deposit', 'closed')
            ->withLostAttempts(1);
    }

    public function testDepositFollowsTheWithdrawal(): void
    {
        self::world()->assertPrecedes(Activity::of('withdraw')->completed(), Activity::of('deposit')->started());
    }

    public function testFailedDepositKeepsTheMoney(): void
    {
        self::world()
            ->onlyArguments('small')
            ->withoutFailures('withdraw')
            ->withoutLostAttempts()
            ->assertWhen(Run::status('failed'), Activity::of('withdraw')->executed()->equals(1));
    }
}
```

Use one list of arguments for each possible delivery. Omit the list for one delivery with no arguments.
For example, `withSignals('exit')` and `withSignals('exit', [])` have the same effect.

```php
use App\SignalWorkflow;
use Temporal\Twa\World;

World::of(SignalWorkflow::class)
    ->withSignals('addName', ['Anna'], ['Ben'])
    ->withSignals('exit')
    ->assertCanFinish();
```

```php
use App\OrderWorkflow;
use Temporal\Twa\World;

World::of(OrderWorkflow::class)
    ->withUpdates('setQuantity', [1], [2])
    ->withUpdates('confirm')
    ->assertCanFinish();
```

| Method | Option |
|---|---|
| `withArguments($name, ...$arguments)` | one named argument tuple. A new name adds a tuple. The same name replaces the tuple |
| `withResults($name, ...$results)` | `results` |
| `withNoResult($name)` | `results` with an empty list: the operation never succeeds. It needs at least one failure |
| `withFailures($name, ...$failures)` | `failures`. Each failure is a message or an array with the keys `class`, `message`, `type` and `nonRetryable` |
| `withSignals($name, ...$arguments)`, `withUpdates($name, ...$arguments)` | `signals`, `updates` |
| `withCancellation()` | `cancellable` |
| `withLostAttempts($count)`, `withMaxMessages($count)`, `withBatchSize($size)`, `withMaxOperations($count)` | `lostAttempts`, `maxMessages`, `batchSize`, `maxOperations` |

### Case

These methods make the case of the rule (the `given` of the rule, see [Cases](rules.md#cases)):

| Method | The case keeps |
|---|---|
| `onlyArguments(...$names)` | the argument tuples with these names |
| `onlyFailures($name, ...$failures)`, `onlyResults($name, ...$results)` | these values of the activity |
| `withoutResults(...$names)` | no result of these activities. The case must keep a failure of each activity |
| `onlySignals($name, ...$arguments)`, `onlyUpdates($name, ...$arguments)` | these argument lists of the message |
| `withoutFailures(...$names)` | no failure of these activities. Without a name: no failure of each activity |
| `withoutSignals(...$names)`, `withoutUpdates(...$names)` | no such message. Without a name: no message of each name |
| `withoutCancellation()` | no cancellation |
| `withoutLostAttempts()` | no lost attempt |
| `atMostMessages($count)`, `atMostBatchSize($size)`, `atMostLostAttempts($count)`, `atMostOperations($count)` | a bound that is not larger |

A case can only remove alternatives. `twa` refuses a case that adds an alternative, and the test gets an error.

### Assertions

| Assertion | The check passes when |
|---|---|
| `assertAlways($test)` | `$test` holds in each state |
| `assertNever($test)` | `$test` holds in no state |
| `assertWhen($condition, $then)` | `$then` holds in each state where `$condition` holds, and such a state exists |
| `assertEventually($test)` | each run gets to a state where `$test` holds |
| `assertLeadsTo($from, $to)` | `$from` holds at least once. Each time it holds, `$to` holds in that state or a later state |
| `assertReachable($test)` | a state where `$test` holds exists |
| `assertStep($from, $to)` | `$from` holds at least once. Each workflow task that starts with `$from` true ends with `$to` true |
| `assertNoStep($from, $to)` | `$from` holds at least once. No workflow task that starts with `$from` true ends with `$to` true |
| `assertPrecedes($first, $then)` | `$then` holds in no state where `$first` does not hold |
| `assertCompensated($action, $compensation)` | in each finished run with a status other than `completed` where `$action` completed, `$compensation` completed, and such a run exists |

- `assertPrecedes` is `assertNever($then->logicalAnd($first->logicalNot()))`. It examines states, not the order of events.
  Thus `$first` must stay true after it starts to hold, for example `completed()`, `started()` or `executed()` at least N.
  With a `$first` that can become false again, the assertion does not show that `$first` came first.
  It cannot order two things that occur in the same step: one workflow task can complete `$first` and start `$then`.
  For a strict order, use `assertNoStep` or `assertStep`.
- `assertNoStep($from, $to)` uses the [`step` rule](rules.md#rules) with `$to->logicalNot()`.
- `assertCompensated` is an `assertWhen` rule with the condition
  `Run::finished()->logicalAnd(Run::status('completed')->logicalNot(), Activity::of($action)->completed())`.
  Thus the status `continued` also needs the compensation.
- `Run::status(string $status): Expression` tests the workflow status.
- `Run::finished(): Expression` tests whether the run has finished.
- `Run::result(string ...$path): Expression` reads the result or a part of it.
- `Run::property(string ...$path): Expression` reads a workflow property or a part of it.
- `Run::continuation(string ...$path): Expression` reads an argument of continue-as-new, for example `Run::continuation('0')`.
- `Run::query(string $name, mixed ...$arguments): Expression` reads the result of the query `$name` with these arguments, for example
  `Run::query('plus', 10)->equals(11)`.
- `Activity::of($name)` gives `started()`, `completed()`, `failed()`, `cancelled()`, `open()`, `calledWith(...$arguments)`,
  `executed()` and `calls()` of an activity or a child workflow. Give the name of the activity type, with the prefix of
  the interface. `open()` holds while an operation has no result. `calledWith()` holds when an operation has exactly
  these arguments. `executed()` counts successful replies and lost attempts. `calls()` counts the operations.
- `Activity::of($name)->with(...$arguments)` gives the same methods for only the operations with these arguments, for example
  `Activity::of('withdraw')->with(Value::any(), 'ref-1', Value::any())->calls()`. `calledWith(...$arguments)` is
  `with(...$arguments)->started()`.
- `Value::any()` in an argument list fits each value, also a value that the model does not know, for example the
  result of `Workflow::sideEffect()`.
- `Message::of($name)->received()` counts the signals or updates with this name that the workflow received.
- `Message::of($name)->sent()` counts the signals with this name that the workflow sent to a child workflow or to an
  external workflow, for example `Message::of('unblock')->with('go')->sent()`. `sentToChild($type)` counts only the
  signals to a child workflow of this type. `sentToWorkflow($id)` counts only the signals to an external workflow with
  this workflow ID.
  `Message::of($name)->with(...$arguments)->received()` counts only the messages with these arguments.
- `Update::of($name)` gives the numbers of updates with this name: `accepted()`, `rejected()` (by the validator or by
  the conversion of an argument, see `rejectedUpdates` below),
  `completed()` and `failed()`. `completedWith($result)` counts the completed updates with this result.
  `Update::of($name)->with(...$arguments)` counts only the updates with these arguments.
- `equals()`, `lessThan()`, `greaterThan()`, `logicalNot()`, `logicalAnd()`, `logicalOr()` and `implies()` join the expressions.
  `oneOf(...$values)` holds when the value is equal to one of the values, for example `Run::result()->oneOf(12, 16, 20)`.
- An assertion is the last call of a `World` chain.

### Standard checks

These assertions need no rule. They look only at the outcomes of their own checks:

| Assertion | Checks |
|---|---|
| `assertCanFinish()` | `StandardCanFinish`: some run finishes |
| `assertFinishes()` | `StandardFinishes`: each run finishes when each signal and update of the world arrives. With `withCancellation()` also `StandardFinishesAfterCancel`: each run finishes after a cancellation request |
| `assertNoOpenOperationAtTheEnd()` | `StandardNoOpenOperationAtTheEnd`: no run finishes with an open operation. An open timer does not count |
| `assertNoPhpError()` | `StandardNoPhpError`: PHP raises no `\Error` in the workflow code, and no call of a typed stub is wrong |
| `assertHandlersFinishAtTheEnd()` | `StandardHandlersFinishAtTheEnd`: no run finishes while a signal or update handler runs. A handler with `HandlerUnfinishedPolicy::Abandon` does not count |
| `assertEachOperationStarts()` | each `StandardStarts_<name>`: some run starts each activity and child workflow |
| `assertSound()` | all the standard checks |

Without a case, the assertions give `"standard": true`. With a case, they give `"standard": {"given": ...}`, and
`twa` makes the standard checks on the model of the case. It refuses a case that adds an alternative,
and the test gets an error, for example `The case of the standard checks adds the failure busy of deposit.`.

### Rule name

The name of the rule is the name of the test method that calls the assertion. Each rule assertion gives one rule. Thus two
assertions in one test method have the same rule name. A rule name and the names `<rule>Applies` and `<rule>Reaches` must not
be equal to a name of the model, for example `BatchSize`, to the name of the model module, for example
`MoneyTransferWorkflow`, or to a TLA+ keyword, for example `LET`. A rule name must not start with `WF_` or `SF_`.
The refusal names the owner of the name: a TLA+ keyword, the module `PhpValues` of the model (for example `Max`), the
model, a standard check, or the rule that defines `<rule>Applies` or `<rule>Reaches`, for example
`The rule name Max is already in use, because the module PhpValues of the model defines it. Give the rule another name.`

### Failure

- A test fails when a check of an assertion has a verdict other than `holds`. The report shows no later assertion of
  the test.
- After `FAILED` and the name of the test come the file and the line of the assertion, each check that fails with its
  verdict and message, the trace when the check gives one, and the command that repeats the check, for example
  `Repeat the check: twa check --text 'tests/php' 'App\MoneyTransferWorkflow' 'target/rules/test-3' 'target/rules/test-3.json'`.
- The runner writes the options of the failed assertion to `<output>/test-<n>.json`. `<n>` is the position of the test
  in the report. When the run engine made the check, the options have `"engine": "run"`.
- In the JSON report, a failed test has `failure` with the same text.
- An unknown activity, property or status gives an error of the test with the error text of `twa`.

### Runner

`twa test` runs the rule files in one process.

```bash
twa test --text tests/php tests/php/rules target/rules
```

Use `twa test [--text] [--run] [--seconds <n>] [--memory <total MB>] <project> <rule file or directory> <output>`.
A directory gives each file with a name that ends with `Test.php`, also in the subdirectories. Each public method of a
class with a name that starts with `test` is one test.

- `--seconds <n>` is the option `seconds` of each check. The default is 60.
- `--memory <n>` is the memory budget of the whole command in megabytes, as `--memory` of `audit`, see
  [Check a whole project](audit.md#check-a-whole-project). The parallel checks divide it. The default is 1024.
- The ranges and the messages are the same as for `audit`. The options file of a failed assertion contains
  `seconds` and the given `memory`.

The runner reads only these constructs:

- the calls of `World`, `Activity`, `Message`, `Update`, `Value`, `Expression` and `Run` of `php/src`. The runner makes
  the options of `twa check` from the calls of each assertion.
- local variables, `$this->property` and its default value, PHP literals and arrays, `X::class`, `X::CONSTANT`,
  and the concatenation of constant texts and integers.
- a call of a method of the same test class, with arguments. The rule name of an assertion is the name of the test method
  that contains the assertion.
- an arrow function or a closure in a local variable, and its call with arguments. A closure gets the variables of its `use` list by value.

Another statement or expression is an error of its test: `The rule file <file>:<line> uses <construct>, which the runner does not read.`.
The runner reads no data provider.

All assertions of all files that have the same workflow class and the same world share one conversion and one call of
`check`. A case (`only...`, `without...`, `atMost...`) is the `given` of its rule. When the shared check stops with an
error, the runner checks each assertion of the group alone. Thus an error belongs only to its own test. The models of
the checks are in the output directory. Up to eight threads run the model checker.

An assertion passes when each of its checks has the verdict `holds`. The verdicts `vacuous`, `possible` and `undetermined`
fail the assertion. The runner uses only the model engine and executes no code of the project. A world that the converter
refuses gives the text of the refusal for each of its tests. `--run` permits the run engine for such a world.

The command below gives this JSON for one file. The time varies.

```bash
twa test tests/php tests/php/rules/ContinueAsNewRulesTest.php target/rules
```

```json
{
    "tests": [
        {
            "file": "tests/php/rules/ContinueAsNewRulesTest.php", "class": "App\\Rules\\ContinueAsNewRulesTest",
            "method": "testSomePageContinues", "line": 20, "passed": true,
            "assertions": [{"class": "App\\ContinueAsNewWorkflow", "line": 22, "check": "testSomePageContinues", "verdict": "holds", "message": null, "engine": "model", "trace": []}]
        },
        {
            "file": "tests/php/rules/ContinueAsNewRulesTest.php", "class": "App\\Rules\\ContinueAsNewRulesTest",
            "method": "testLastPageDoesNotContinue", "line": 25, "passed": true,
            "assertions": [{"class": "App\\ContinueAsNewWorkflow", "line": 27, "check": "testLastPageDoesNotContinue", "verdict": "holds", "message": null, "engine": "model", "trace": []}]
        }
    ],
    "summary": {"tests": 2, "passed": 2, "failed": 0, "errors": 0, "seconds": 0.348091125}
}
```

- `assertions` has one item for each check of each assertion that ran. `class` is the workflow class of the assertion.
- A test with an error has `error` with the text. A failed test has `failure` with the text of the failure.
- `--text` prints one line for each test: `ok`, `FAILED` or `ERROR`. After `FAILED` comes the text of the failure, see
  [Failure](#failure). The last line counts the tests.
- The exit code is 0 when each test passes and 1 when a test fails. A test that has only undetermined or possible checks gives 3
  in place of 1. A test with an error gives 2 when no test fails. An incorrect command and a project error also give 2.
  Code 2 takes priority over code 3.
