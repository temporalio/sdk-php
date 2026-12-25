# Determinism check

Workflow code must be deterministic. On replay it must make the same commands. The `lint` command finds the PHP constructs
that can break this rule:

```bash
twa lint tests/php 'App\Lint\DeepCallWorkflow'
```

The command prints a JSON list. It exits with `0` for an empty list and `1` for findings.
On an error it writes the text to stderr and exits with `2`.

Without a class, the command checks each workflow class of the project in one process:

```bash
twa lint tests/php
```

Each finding has the field `class`: the first class, in name order, that reaches the construct.
A construct that a later class also reaches is not given again. The list is in the order of the files and the places.

```json
[
    {
        "class": "App\\Lint\\DeepCallWorkflow",
        "construct": "date()",
        "reason": "wall clock",
        "message": "The time is different in a replay. Use Workflow::now().",
        "possible": false,
        "file": "workflows/Lint/Tax.php",
        "line": 11,
        "column": 16,
        "start": 132,
        "end": 136,
        "chain": ["App\\Lint\\DeepCallWorkflow::run", "App\\Lint\\Pricing::total", "App\\Lint\\Tax::rate"]
    }
]
```

- `message` tells what goes wrong and what to write in its place.
- `possible` is `false` when the code certainly has the effect. It is `true` when the effect depends on a value that the
  tool does not know. Then the field `through` names that value, for example `an argument that is not known`.
  When one way to a construct is certain, the finding is certain.
- `chain` is the path of calls from a handler of the workflow to the method that contains the construct.
  A finding in the handler itself has a chain of one item. The check reports each construct once for each file and line.
- `file` is relative to the project directory. `line` and `column` give the start of the construct. `start` and `end`
  are its byte offsets in the file.

### What the command does not read

The command writes two more lists to stderr.

- A line for each workflow class that it did not check, with the file, the line and the reason:

  ```text
  src/EmptyWorkflow.php:13: The class Example\EmptyWorkflow is not checked: it has the workflow attribute and no workflow method.
  ```

  The other classes are checked. The exit code is `2`.

- The calls that it could not follow. An effect of such a call is not in the findings:

  ```text
  Not read: 1. The findings do not contain an effect of these calls.
    the function absent: workflows/Callables/AbsentFunctionWorkflow.php:20
  ```

  Each line has one cause, its first place, the number of other places and the number of calls on its result.
  This list does not change the exit code.

### How the check reads the code

The check starts at the constructor and at each method with `#[WorkflowMethod]`, `#[SignalMethod]`, `#[UpdateMethod]`,
`#[UpdateValidatorMethod]` or `#[QueryMethod]`, and at each handler that the code registers. It follows the values through
the code: a class name, a method name or a callable in a variable, in a property or in an array is known where the code
calls it. Thus it reads only code that a run can reach. It does not run the code.

- It follows calls into the project and into the packages in `vendor` that the project calls. The place of a finding is
  always in the project. For a construct inside a package it is the call of the package, and the construct names both, for
  example `microtime() in tr()`.
- For the PHP functions and for some classes of packages it has a table with their effects.
- The code of `Workflow::sideEffect()` runs once and a replay reads its result. Thus the check skips the closure.
  It examines the code that makes the closure.
- A function of the project with the same short name as a PHP function, for example `App\time()`, hides the PHP function,
  as in PHP.
- The check finds a class at its PSR-4 path or in a file that `classmap` or `files` of `composer.json` lists, or in a
  [file outside the autoload](usage.md#classes-outside-the-autoload), as `check` does. When two files declare a class, it
  reads the file that Composer loads. It reports a class that Composer cannot choose as not checked.

| Reason | Constructs |
|---|---|
| `wall clock` | The current time, a date without a full text, a UUID or ULID that contains the time |
| `random value` | The random functions and engines of PHP, `password_hash`, `uniqid`, the keys of Sodium and OpenSSL, UUID and ULID |
| `blocking sleep` | `sleep`, `usleep`, `time_nanosleep`, `time_sleep_until` |
| `environment` | Environment variables, `$_SERVER` and the other superglobals, `php.ini`, the process, the host, the memory, object numbers, `config()`, and a static property that other code changes. See [Environment](#environment) |
| `shared state` | A write to a static property, a `static` variable or a global variable, and a PHP function that changes the process, for example `ini_set`, `setlocale`, `gc_collect_cycles` |
| `input` | A read of a file, a directory, a stream, a socket, a database, cURL or DNS |
| `output` | A write to a file or a process, `echo`, `print`, `var_dump`, `error_log`, `header`, `mail`, and a logger that is not `Workflow::getLogger()` |
| `end of the process` | `exit` and `die` |
| `replay` | `Workflow::isReplaying()` decides a command, a wait, a write to a property, a result or an exception |
| `dropped promise` | An activity, a child workflow, a timer or an await whose promise no code reads. See [Dropped promise](#dropped-promise) |
| `lost message` | A write that erases the data of a signal or an update. See [below](#data-of-a-message-that-the-workflow-erases) |
| `stale lock` | A value from before a lock. See [below](#data-that-the-workflow-reads-before-a-lock) |
| `unbound handler` | A handler for `Workflow::registerSignal()`, `registerUpdate()` or `registerQuery()` that is a method of another object or of a parent class. The SDK cannot bind it, so each message fails |
| `undeclared input` | A parameter of a constructor with `#[WorkflowInit]` that the workflow method does not declare. The SDK decodes it without a type |

### Environment

A read of the environment is a finding when its value, or a condition that depends on it, decides one of these:

- which commands the run sends,
- a part of a command that a replay compares, for example the name of an activity,
- which wait goes on.

A replay does not compare the result of the workflow, the arguments of an activity and the time of a timer. Thus a value
that only gets there is no finding.

### Dates

- No argument, `null` and a constant text without a full date use the clock, for example `now`, `+1 day`, `12:30` or an
  empty text. The finding is certain.
- A constant text with a full date is no finding, for example `2024-01-01`, `1 March 2024` or `@0`.
- A text that the tool does not know, for example a date from the input of the run, is a possible finding. Only a text
  with no full date reads the clock. When each text of your data has a full date, the code is correct.
- `strtotime` with a base time does not use the clock.

### Queries and validators

A replay does not run a query handler or an update validator. Thus a clock, a random value or the environment that only
such a method reads is no finding. A `sleep` in it is a finding, because it stops the worker. A method that the workflow
also calls keeps its findings.

### Data of a message that the workflow erases

`lint` also finds a write that erases the data of a signal or an update before the workflow reads it. The reason
is `lost message`.

```php
yield $this->mail->ask($person);
$this->answer = null;
yield Workflow::await(fn(): bool => $this->answer !== null);
```

An answer that arrives while `ask` runs is lost, and the workflow waits for ever. Put the write before the `yield` that asks.

- The check starts at the workflow method and follows the methods of the class. It reports the write of a constant or an
  empty array to a property of `$this` when all of these are true: a signal method or an update method also writes the
  property, no code read the property after the last `yield`, and the next `yield` waits for the property with
  `Workflow::await()` or `Workflow::awaitWithTimeout()`.
- It gives no finding when each write of the message methods puts the same constant into the property, for example `true`.
- It gives no finding when the message methods read a different property that the workflow writes after the last `yield`,
  because such a property can close the workflow for messages during that `yield`.

### Data that the workflow reads before a lock

`lint` finds a value or a condition that the code computes before a lock and that the locked code makes old. The reason
is `stale lock`.

```php
$removed = $this->units - $units;
yield Workflow::runLocked($this->mutex, function () use ($removed, $units) {
    yield $this->payments->refund($removed);
    $this->units = $units;
});
```

Two updates that arrive together compute `$removed` from the same `$this->units`, and the second refund is too large.
Compute the value in the locked code.

- The check knows `Workflow::runLocked()` with a closure, and `$mutex->lock()` with an `$mutex->unlock()` after it.
- It reports a variable that the locked code uses, and a condition of an `if` that guards the lock, when they read data of `$this`
  that the locked code writes. A call of a method of the class that can throw is such a condition too. It follows the methods of the class and the variables that hold an object of `$this`.
- It gives no finding when the locked code reads the data again before the write, when the code writes the data between the
  read and the lock, or when no signal or update method can run the code or write the data.

### Values that continue-as-new drops

`lint` finds a value that the run changes in each round and gives to operations, and that the arguments of continue-as-new
do not contain. The reason is `The run changes this value and gives it to operations. The arguments of continue-as-new do not
contain it, so the next run starts again with the first value.`

```php
$this->labels++;
yield $this->shop->send("$depot-{$this->labels}");
if (Workflow::getInfo()->shouldContinueAsNew) {
    return yield Workflow::continueAsNew('Depot', [$depot]);
}
```

The next run uses the label `1` again. Give the value to the next run in the arguments of continue-as-new.

- The check knows `Workflow::continueAsNew()` and `Workflow::newContinueAsNewStub()` with the type of the same workflow.
- It examines the properties of `$this`, the parameters and the variables of the methods. It follows the calls of the methods of
  the class.
- It reports a value only when an operation gets it again after an earlier round changed it, and no code sets it to a constant
  between.
- It gives no finding for a value that ends the loop or the run, for example `if ($rounds > 100)`, and for a value that the code
  also sets from an operation or from a different value.
- It does not examine a value that only a result, a log or a timer uses.

### Keep replay deterministic

- Random values can change on replay, so use `Workflow::uuid()` for an ID or `Workflow::sideEffect()` to record a value.
- The host clock and delays differ on replay, so use `Workflow::now()` for time and `Workflow::timer()` for a delay.
- Worker state can change between tasks, so pass configuration as input or read host state in an activity.
- Local files and streams can change or receive duplicate writes, so access them in an activity.
- Network responses can change and replay can repeat a request, so send requests in an activity.

### Dropped promise

A call without `yield` starts the operation and goes on at once. The workflow does not see a failure of the operation, and
`Workflow::await()` does not stop the workflow. The check reports a call that is a full statement, and a promise in a
local variable or a list that no code of the method reads. Put `yield` before the call, or collect the promises and
yield `Promise::all()`.

- `Workflow::async()`, `Workflow::asyncDetached()` and `Workflow::continueAsNew()` are permitted. Use
  `Workflow::async()` for an operation that runs beside the workflow.
- An open timer has no effect after the end of the run, so `StandardNoOpenOperationAtTheEnd` permits it. Only this check
  reports a timer that no code waits for.
- The check does not find a promise that a second assignment to the same variable replaces.
- It does not find a promise that a method returns to a caller that ignores it.
- It assumes that a workflow method is a generator. A fork of the SDK where a call waits without `yield` gets findings
  that do not apply.

### Limits

- A finding is not given for a call in the list of the calls that were not read.
- The time of a timer or a wait from the environment is no finding, also when a change of the configuration makes it `0`.
  The SDK sends no timer for `0`, so such a change breaks a replay.

## Mago

Mago 1.68 or later shows the findings of `lint` in `mago lint`.
Put this block into the `mago.toml` beside `composer.json`:

```toml
[source]
paths = ["src"]

[extension-hosts.twa]
command = ["twa", "mago-worker", "."]
workers = 1
```

- The worker checks the whole project once when it starts. Then it answers each file from that result.
  Each additional worker checks the whole project again, thus use `workers = 1`.
- Mago sends only the files of `[source] paths`. A finding in a different file is not shown.
  Add each PSR-4 root of `autoload` and `autoload-dev` in `composer.json` to `[source] paths`,
  for example `paths = ["src", "util-src"]`.
- The rule `twa/determinism` (error) gives the findings at the place of the construct.
  The rule `twa/unreadable` (warning) gives a workflow class that the check cannot read, at the class declaration.
  A workflow file with a syntax error gets this finding at the line of the error.
- Mago does not run `audit`. A model check takes seconds for each class. Run `audit` as a separate command.

Change the level of a rule or exclude files from it in `[linter.rules]`:

```toml
[linter.rules]
"twa/determinism" = { level = "warning", exclude = ["src/Legacy/**"] }
```
