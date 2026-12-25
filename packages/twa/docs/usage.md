# Usage

Install the [everystate](https://github.com/mattzcarey/everystate) model checker:

```bash
brew install mattzcarey/tap/everystate
```

Check a workflow for code that can give different results on replay.

```bash
twa lint tests/php 'App\TripBookingWorkflow'
```

Convert a workflow of a Composer project and check the model:

```bash
twa check tests/php 'App\TripBookingWorkflow' target/trip options.json
```

```bash
everystate target/trip/TripBookingWorkflow.tla
```

Warning: the configuration file that this command writes, for example `target/trip/TripBookingWorkflow.cfg`, holds
only the `invariants` and the `properties` of `options.json`. It does not hold the `rules` or the standard checks. A run
of `everystate` on it can report no error when `check` reports a violation. Use `twa check` for the rules.

Only one command at a time can use an output directory. Each command that writes into an output directory locks the
file `.lock` in it until the command ends. A second command on the same output directory stops at once with exit code 2.
The output directory must not be the project directory or lie inside its `vendor` directory, because the tool
overwrites the files there that have the names of its model files. The tool compares the paths after it resolves links
and `..` steps, also when the `vendor` directory does not exist yet. An option that a command does not have stops the
command with exit code 2.

A file that the tool cannot read, for example `options.json`, stops the command with exit code 2. The message names the
path. For a relative path it also names the directory that the tool reads the path from. A JSON file that nests values
deeper than 127 levels, for example `options.json` or `composer.json`, stops the command with exit code 2. The message
gives the limit.

The tool reads a class name as PHP does. A leading backslash is permitted, and the case of the letters is free:
`'\App\TripBookingWorkflow'` and `'app\tripbookingworkflow'` give the same class. A name with forward slashes stops
with exit code 2. When the class does not exist, the message gives the nearest workflow class name. It lists the
workflow classes when the project has 1 to 6 of them. When the PSR-4 file of the class is empty, the message names the
file. When two files of the PSR-4 directories, `classmap` and `files` of `composer.json` declare the same workflow class, `check` and
`audit` refuse the class with exit code 2 and name both files. A second declaration under `vendor` does not count.
The tool accepts a workflow class only when Composer can load it: from the PSR-4 path of the class, or from a file that
`classmap` or `files` of `composer.json` lists. A class without a PSR-4 prefix of the project is different, see
[Classes outside the autoload](#classes-outside-the-autoload). Else `check` and `audit` refuse the class with exit code 2. The
message names the file and the PSR-4 path. `audit` of a project refuses that class and goes on with the others.
`lint` reads the file that Composer loads and also reads a class in a different file.

The name of the model module is the short name of the class. A PHP name that is not an ASCII TLA+ identifier, for
example `Café`, becomes `U_` and the hexadecimal UTF-8 bytes of the name, for example `U_436166c3a9`. The same rule
applies to the property, variable and method names in the model. The reports show the PHP names. If the module name is
a TLA+ keyword, the name of a module of the checker, for example `Sequences` or `PhpValues`, or the name of the
configuration of a check, for example `StandardCanFinish`, the module name gets the suffix `Workflow`, for example
`SequencesWorkflow`.

`options.json` describes the environment of the workflow:

```json
{
    "arguments": ["Anna"],
    "failures": { "bookFlight": ["full"], "cancelCar": ["busy"]},
    "invariants": {
        "ReportsTheOriginalFailure": "Status = \"failed\" => Result.previous.message = \"full\""
    }
}
```

This invariant fails. A failed compensation replaces the original failure of the trip.

| Option | Meaning | Default |
|---|---|---|
| `arguments` | The arguments of the workflow method: a list, or an object of named lists | the default of each parameter, or one value of its declared type, or a value that the model does not know |
| `results` | Possible results of each activity or child workflow. An empty list prevents success and requires at least one failure | The model uses `null` for `void` or `null`, both values for `bool`, `1` for `int` and the operation name for `string`. An operation with no return type and no `#[ReturnType]` gives a value that the model does not know. The model does not know the value of a result of another type. Set `results` for other types |
| `failures` | The failures of each activity, child workflow or Nexus operation or signal to another workflow. A text is the message of an `ApplicationFailure`. The kind of the failure is then not known. An object can have the keys `class`, `message`, `type` and `nonRetryable`, for example `{"class": "ApplicationFailure", "type": "Declined", "nonRetryable": true}` or `{"class": "TimeoutFailure", "type": "StartToClose"}`. The model does not know a key that you omit, so `{}` is a failure with nothing known. A failure with the key `class` has no cause, except the wrapper classes such as `ActivityFailure`. See [Failures of operations](model.md#failures-of-operations) for the possible classes | none |
| `signals`, `updates` | The possible arguments of each signal or update: a list of deliveries, and each delivery is a list of arguments. For example `"signals": {"exit": [[]]}` permits one delivery of `exit` with no arguments, and `"signals": {"addName": [["Anna"]]}` one delivery with the argument `"Anna"`. An empty list `[]` permits no delivery | none |
| `maxMessages` | The maximum number of signals and updates in one run | `1`. For `StandardFinishes`, each message of `signals` and `updates` can arrive |
| `cancellable` | The workflow can get a cancellation request | `false` |
| `flags` | An object with boolean values. Set `workflowDeferredHandlerStart` to start the main method after the first signal and update handlers start. Set `propagateCancellationToNewScopes` to pass cancellation to new nested scopes and awaits. | Both are `false` |
| `batchSize` | The maximum number of events in one workflow task. It must be 1 or more. `check` keeps the default. `audit` starts with 2, see [Audit](audit.md) | `1` |
| `lostAttempts` | The number of activity attempts that run, but do not report a result | `0` |
| `maxOperations` | The maximum number of operations in one run: activities, timers, child workflows and signals to other workflows. An open run that starts more operations stops | no limit |
| `invariants` | The model checks each named TLA+ formula in every state. Each formula gets its own verdict. | none |
| `properties` | The model checks each named temporal TLA+ formula on every run. Each formula gets its own verdict. | none |
| `rules` | The rules that `twa check` examines, see [Rules](rules.md#rules) | none |
| `standard` | Add the standard checks: `true`, `false` or `{"given": {...}}`, see [Standard checks](rule-files.md#standard-checks) | `true` in `check` when the options have no `rules`, no `invariants` and no `properties`, else `false` |
| `seconds` | The maximum processor time of one check, in seconds, see [Limits of a run](#limits-of-a-run) | 60 in the commands `check`, `test`, `compatible` and `conform`, 20 in `audit` |
| `memory` | The memory budget of the whole tool in megabytes: the tool process and its model checker processes together. Set at least 2 MB, see [Limits of a run](#limits-of-a-run) | 1024 |
| `alternatives` | `"types"`: an activity or child workflow without `results` gets the results of its declared return type. `bool` gives `true` and `false`. `int` gives `0` and `1`. An enum gives each case. An object gives the alternatives of the properties that the code reads, see [Check a whole project](audit.md). `array` and `iterable` give an empty array. A nullable type also gives `null`. For other types the model uses the defaults in `results` above. If the type gives no value, the model stops with `Set the results of <name>. Give the option "results": {"<name>": [<result>]}.` | the defaults in `results` above |
| `matcherKeys` | The model looks up `results` and `failures` by exact name first. If that fails and this option is `true`, it uses the first key with the same text after the last dot. For example, `Old.pay` matches `New.pay`. | `false`. `snapshot` and `compatible` set it to `true` |

The integer options have these ranges: `maxMessages`, `lostAttempts` and `maxOperations` from 0 to 2147483647, `batchSize`
from 1 to 2147483647, `seconds` from 0 to 86400 (one day) and `memory` from 2 to 1048576 (1 TB). The model checker has no integer
larger than 2147483647. A value outside its range stops the command with exit code 2.

A key that occurs twice in one object of the options, at any depth, stops the command with exit code 2.
An `arguments` list, or one tuple of it, with more values than the workflow method has parameters stops the command
with exit code 2. The message names the first extra value. A method with a variadic parameter takes any number of values.

The model has only integers from -2147483647 to 2147483647. A larger integer in `arguments`, `results`, `signals`,
`updates` or `rules` stops the command with exit code 2. A float in `results` or `rules` does the same.
A float in `arguments`, `signals` or `updates` is a value that the model does not know.
A constant expression in the workflow code with a value outside this range stops the conversion. An addition, a
subtraction, a multiplication, `++`, `--`, `+=`, `-=` or `*=` with a result outside this range stops the
check with the verdict `error`. The message names the file and the line of the expression. PHP gives a larger integer or
a float there.

An object of named lists puts all the lists into one model. Each run starts the workflow with one of the lists:

```json
{
    "arguments": { "small": ["A", "B", "ref", 10], "large": ["A", "B", "ref", 1000000]}
}
```

- A name starts with a letter and contains only letters, digits and `_`.
- The converter compiles the workflow for each list. Thus one parameter can get values of different types in the lists,
  for example `null` and a text for `?string`.
- The checker examines all lists together. One matching run from any list satisfies `reachable`.
  The start event names the list, for example `[event |-> "start", arguments |-> "large"]`.

A formula can use these names:

- `Status` is `"new"`, `"running"`, `"completed"`, `"failed"`, `"cancelled"`, `"continued"` or `"stuck"`.
  The SDK gives these outcomes to a PHP `\Error`, for example a `TypeError`, that leaves the workflow code:
  - A workflow method that is not a generator: the SDK changes a `TypeError` into
    `Temporal\Exception\InvalidArgumentException` with the `TypeError` as the previous error. The status is `"failed"`.
    Another `\Error` stops the workflow task, thus the status is `"stuck"`.
  - A signal or update handler that is not a generator: the SDK ignores a `TypeError`. The signal ends and the update
    completes with `null`. Another `\Error` stops the workflow task. A `TypeError` of a dynamic handler stops it too.
  - A generator, before or after a yield: each `\Error` stops the workflow task.
  - A query: the query has no result.

  `StandardNoPhpError` finds each of these errors.
- `Result` is the result or the failure of the workflow.
- `Workflow` contains the properties of the workflow object.
- `Executed(name)` counts successful replies and lost attempts. A failed reply adds nothing.

### Classes outside the autoload

A project can load its classes with an autoloader of its own. Thus the tool also finds a class in a `.php` file that
`composer.json` does not name. The name of the file is free.

- A class of the autoload of the project or of an installed package wins over a class outside the autoload.
- A class with a PSR-4 prefix of the project must be at its PSR-4 path or in `classmap` or `files`, because Composer loads it
  from there only. The tool ignores such a class in another folder.
- When two files outside the autoload declare one class, the tool names both files and refuses each workflow that needs
  the class. It goes on with the other workflows.
- The tool does not enter `vendor`, `node_modules`, `test`, `tests`, `stub`, `stubs`, links, and folders whose name starts
  with a dot. The case of the letters is free.
- A folder with its own `composer.json` is another project. The tool does not enter it. Give that folder as the project
  directory.
- A file that the tool cannot parse is an error only for a workflow that needs its class. `audit` and `lint` of a project
  also name such a file when it contains the name of a workflow class or interface.

### Limits of a run

The commands `check`, `test`, `compatible` and `conform` use 60 seconds when you give no `seconds`. A check that needs more
time gets `undetermined`, never `holds`. `compatible` and `conform` also give `undetermined` with exit code 3. Give a larger
`seconds` for a long search.

The limit `seconds` is processor time, not wall time. It counts the tool and the runs of the model checker of a check. Thus a
slow or loaded computer gives the same verdicts. When the time ends or a run passes `memory`, the tool stops the run, and the checks without an answer give `undetermined`. The full search of the other checks
of the model does not start, because it examines the same states. One exception applies to `memory`, see [Runs of the model checker](#runs-of-the-model-checker):
each invariant of the group of invariants that must hold gets its own run. A run that passes `seconds` does not run again.

A wall time limit stops a run that uses almost no processor time: 30 seconds plus 200 times its processor time. The tool
starts the same run one more time, and the stopped run does not count in `seconds`. When the second run also stops, the check
gets the verdict `undetermined` with the message
`The check stopped at the wall time limit, because the model checker used almost no processor time. Stop other programs on this computer, then run the command again.`

The option `memory` is the budget of the sum of the memory of the tool and its model checker processes. The
tool keeps 64 MB for itself, and the checkers that run at one time share the rest. The checker
gets `-Xmx` of the share minus a reserve of 128 MB, because the checker process uses more memory than its heap. When
less than 2 MB is left, no checker starts. The check gets the verdict `undetermined` with the message
`The check stopped at the memory limit of <n> MB before the model checker started. Give a memory limit of at least <m> MB.`
`<m>` is 64 MB plus 130 MB for each parallel checker, rounded up to the next power of two. A smaller
bound or world does not help here: give the larger memory limit first. While the checker runs, the tool reads
the memory of the checker process: the physical footprint on macOS and the resident memory on Linux. When it passes the
share, the tool stops the checker as at the memory limit. This also applies to `everystate conform`, which has no `-Xmx`,
and to the trace that the checker writes after a violation, which `-Xmx` does not count. The time limit `seconds`
also covers the conversion. When the conversion passes it, each check gets the time message and no checker starts.

The checker also stops with the exit status 255 for an error that is not a memory error. Then the tool shows the
sentence of the checker as an error. Only a checker output with `java.lang.OutOfMemoryError` gives the memory message.

- A temporal check gets the verdict `undetermined` with the message
  `The check stopped at the time limit of <n> seconds. Give the option maxOperations or a smaller world.`, or
  `The check stopped at the memory limit of <n> MB. Give the option maxOperations or a smaller world.`.
- For each other check, the tool samples runs: `everystate -simulate num=10 -depth <d> -seed 1` with the depths 128, 256,
  512, 1024 and 2048. Each sample has the same limits. The seed is fixed, thus each run of the tool samples the same runs.
- `everystate conform` replays the trace of a sampled finding on the model. A replayed violation of an invariant gets the
  verdict `violated` with the trace. A replayed state of a `reachable` rule, of `<rule>Applies`, of `<rule>Reaches`, of
  `StandardCanFinish` or of `StandardStarts_<name>` gets the verdict `holds`.
- Without a finding the verdict stays `undetermined`. If no sample finishes, the tool gives the time or memory message above.
  If a sample finishes, the message includes the number of runs and the last depth that finished. For a time limit it gives
  `The check stopped at the time limit of <n> seconds. <r> sampled runs to the depth <d> found no violation. Give the option maxOperations or a smaller world.`.
  For a memory limit it gives
  `The check stopped at the memory limit of <n> MB. <r> sampled runs to the depth <d> found no violation. Give the option maxOperations or a smaller world.`.
  A sample that passes a limit ends the sampling.

The bound `maxOperations` also stops runs. A check that must hold for each run gets `holds` only when the bound stops
no run of its model. When the bound stops a run and the check finds no violation, the verdict is `undetermined` with
the message `The check <check> found no violation before the bound maxOperations = <n> stopped a run. Give a larger maxOperations.` When the check has more than one start, the message also names the start of that run, for example `The run begins with start(1, 0).`
When a handler of the workflow has a loop with the condition `true` and no `break`, `return` or `throw` in it, and the
last operations of the stopped run repeat, the advice changes to
`The run repeats <operations> and can go on with no end. Give a world that ends the loop with the option signals, updates, failures or cancellable.`
Each operation has its place in the project, for example `timer in SubscriptionWorkflow.php:43`. An operation that the
code starts at more than one line, or only in `vendor`, has its name only.
One search of `BeforeTheBound` for each model tells whether the bound stops a run. It runs only with `maxOperations`, and
only when a verdict needs it. A check that finds a state, for example `reachable` or `StandardCanFinish`, keeps `holds`.

### Runs of the model checker

Each run of `everystate` has one thread (`-workers 1`).
One run examines all the invariants that must hold (configuration `checks-that-hold.cfg`). When this run finds a
violation, the violated invariant gets its trace, and one more run examines the other invariants. When this run
stops at the memory limit, each invariant gets its own run.
The checks that look for a state where an operation started (`StandardStarts_<name>`, and `reachable`, `<rule>Applies`
and `<rule>Reaches` on `started`) share runs: a run looks for a state where at least half of the remaining operations
started (module `<workflow>_Cover.tla`). The operations that started in its last state are found. When no such state
exists, the next run looks for half as many. A run looks for more than one operation only when an earlier run of the
model examined all its states. Else each run looks for one operation. Each other check has its own run and its own
configuration `<check>.cfg`. The runs of invariants identify a state only by the variable `state` (`VIEW StateKey`),
because the next states do not depend on `batch`. The outcomes are the same as with one run for each check.

### Result cache

`check`, `test` and `audit` keep each finished run of the model checker in the directory `cache` of the output directory.
A later command that makes the same run reads the result from the cache and starts no checker. The report does not change.
The key of a run is the SHA-256 hash of these items:

- the text of the model module and of each module that it extends or instantiates,
- the configuration of the run and the arguments of the checker, except `-workers` and `-Xmx`,
- the output of `everystate -version`.

The cache keeps a run that ends with an answer of the model: a verdict, or an evaluation error of the model, for example a
failed `Assert` of the runtime (exit codes 75 and 76). For a run that `seconds` or `memory` stopped, it keeps the limit in
`<key>.stop`. The same run starts again only with a different `memory`, or with more time than the stopped run had. Each entry has the processor time of its run, and
the tool counts it again in `seconds`. Thus a warm cache does not change the verdicts at the same limits. The cache does not keep a run that
a signal or the wall time limit stopped, another run with exit code 255 or a run with a setup error.
You can remove the directory `<output>/cache` at any time. The tool never removes an entry.

After the run, the tool keeps the answer only when the lock file of the output directory is still its own file and the
model text on disk gives the same key again. An entry holds its key and the length of each part. A link, an entry under
another key and an entry with other lengths are misses: the check runs again. A cache that the tool cannot read or write
does not stop the check.

`audit` also keeps the time of each class in `<output>/cache/audit-milliseconds.json`. The next audit starts the class
that took the most time first. The classes with no kept time start before the others, the largest file first. The report
order does not change.

## Exit codes

Use these codes for all commands, with JSON or text output.

| Code | Meaning |
|---|---|
| 0 | The command succeeded. All checks hold. |
| 1 | A check is violated or vacuous, a test failed, lint or audit found a problem, the versions are incompatible, or the history does not conform. |
| 2 | Incorrect arguments, invalid options, a missing file or a conversion error prevented an answer, or a check has the verdict `error`. |
| 3 | At least one check is undetermined and no check failed, or a limit stopped `compatible` or `conform` before an answer. A check is `possible` and no check failed, or `compatible` depends on a [choice](model.md#unknown-conditions). A check without a violation is undetermined when `maxOperations` or the bound of a loop on unknown data stopped a run. |

A violation, a vacuous check or a finding takes priority over an error, and an error takes priority over an undetermined or possible check.
An error that belongs to one check, for example a rule that compares a value that the model does not know, is the outcome
of that check with the verdict `error` and the error as its message. The other checks keep their outcomes. An error of the
whole model, for example a refusal of the converter or a model checker that does not start, stops the command with code 2.
An audit that checked at least one class keeps the classes that the converter refuses in the report. These refusals do not
change the exit code. An audit that checked no class gives 2.

When the standard output closes before the report is written, for example with `| head -1`, the command stops its
child processes, removes its temporary directories and ends with exit code 141 without a message.

The tool makes its temporary directories in `twa-children` in the system temporary directory. At the start, it
removes the directories of earlier runs that ended.

## Refusals

A refusal of the converter names the file and the line. One more sentence tells what to do when the tool knows a
replacement:

| Refusal | Action |
|---|---|
| A PHP construct that the converter does not know | No sentence. [Model](model.md) lists the constructs that the converter reads |
| `random_int()` outside a side effect | `Write Workflow::sideEffect() in its place, because the tool reads that construct.` |
| A change ID or a bound of `Workflow::getVersion()` that is not constant | `Write a constant text in its place, ...` or `Write a constant integer in its place, ...` |
| A missing or wrong value in `arguments`, `signals`, `updates`, `results` or `failures` | `Give the option ...` with the option and its JSON shape, for example `"arguments" with a value for $x, for example "arguments": [<value>]` |
| A value without a declared type, an array without a declared item type, an activity ID that a foreign builder makes | `Write ... in its place, because the tool reads that construct.` with the construct, for example `an activity stub from Workflow::newActivityStub()` |
| A call on a class or `new` of a class that has no source in the project, with an argument that is not data | `Run composer install so that vendor/composer/installed.json lists its package, or add its source to autoload in composer.json.` |
| A class with a parent that has no source in the project, when the code catches it or tests it with `instanceof`, or throws it | The reason names the class and the absent parent. The same `Run composer install ...` sentence. |
| A workflow class with a parent, a trait or an interface that has no source in the project, or a call of a method whose body is in such a parent | The reason names the class. The same `Run composer install ...` sentence. |
| A class that PHP cannot load: a method with `yield` and a return type such as `void`, or a parameter type that is different from the type in the interface | `Declare the return type \Generator.` or `Declare the same parameter type, or import the class with use.` |
| A call on the result of a method that returns a class with no source in the project | The same `Run composer install ...` sentence. |
| Another read of a value that the model does not know, for example a call of a method on it | The action of the source of the value: the sentences in this table for a class, a function or a method without source or return type, else no sentence |
| A call on the result of a method that has no return type | `Declare a return type that names the class of the value.` |
| A Nexus endpoint or a Nexus service that is not constant | `The tool cannot check this construct yet.` |
| A loop that never ends | `The workflow task does not end, because the condition is always true and the body does nothing.` |
| `Workflow::isReplaying()` that is not only for the logger, in `compatible` and `conform` | `The tool cannot check this construct yet.` |

The converter refuses a name or a text that is not valid UTF-8 with `Unsupported text that is not valid UTF-8`. This
includes a text that an escape such as `"\xFF"` makes. A statement gets the refusal when the model reaches it. A
declaration outside the method bodies of a class, for example a property name, refuses the whole class. A docblock that
is not valid UTF-8 counts as absent.

The tool refuses an interface, an abstract class, an enum or a trait as the workflow class with exit code 2. The
message names up to six concrete workflow classes of the project that implement, extend or use it. As in the SDK, a
class with `#[WorkflowMethod]` on more than one method is refused. The SDK skips a static or non-public workflow method.
When no other workflow method is left, the tool refuses the class, because the SDK cannot start it.

The tool refuses a project whose `temporal/sdk` gives the result of an activity call and not a promise, for example a
fork that waits in the call: `The temporal/sdk of the project gives the result of an activity call and not a promise. The tool has the rules of the official temporal/sdk, where the call gives a promise. Install the official temporal/sdk.`

## Text report

Put `--text` directly after `check` to print a report in a terminal or a CI log.

```bash
twa check --text tests/php 'App\MoneyTransferWorkflow' target/transfer options.json
```

The report shows each verdict and the totals. Each numbered line shows one workflow task: one batch of events.
The start event shows the arguments of the run, including generated values.
The arrows show the workflow commands for that batch. When the converter knows which PHP lines can send a command,
`at` lists those lines. The tool omits `at` for cancellation requests, update replies and failures with no known throw site.
The report escapes line breaks and control characters in values as in JSON. Each value stays on one line.
The flag keeps the same exit code. Omit it to get JSON.

A violated rule has more lines after its message:

- `This part of the rule never becomes true` gives the part of a `reachable`, `eventually` or `leadsTo` rule
  that the run does not reach. For an `undetermined` check the line starts with
  `Within the bounds of this run, this part of the rule never becomes true`, because a larger bound can reach the part.
- `In the last state of the trace` gives each value of the rule in the last state of the trace.
  A value that the model does not know is `unknown`.
- A run that stays in its last state for ever ends with a sentence that tells why: the run ends, or the options
  do not allow the events that end the wait.
- A rule that the bound stops names `maxOperations` and its value.

This example checks the transfer of `samples-php` with a failed deposit:

```json
{
    "arguments": ["A", "B", "ref", 100],
    "failures": { "MoneyTransfer.deposit": ["account closed"]},
    "rules": {
        "DebitHasCredit": {
            "when": { "condition": "finished", "then": { "equals": [{ "executed": "MoneyTransfer.deposit"}, { "value": 1 }]} }
        }
    }
}
```

```bash
twa check --text samples-php/app 'Temporal\Samples\MoneyTransfer\AccountTransferWorkflow' target/transfer options.json
```

```text
Temporal\Samples\MoneyTransfer\AccountTransferWorkflow
  violated      DebitHasCredit: The rule DebitHasCredit is violated
      In the last state of the trace: finished = true, executed(MoneyTransfer.deposit) = 0
      1. start("A", "B", "ref", 100)
         -> ExecuteActivity MoneyTransfer.withdraw("A", "ref", 100) at src/MoneyTransfer/AccountTransferWorkflow.php:36
      2. the result null of MoneyTransfer.withdraw
         -> ExecuteActivity MoneyTransfer.deposit("B", "ref", 100) at src/MoneyTransfer/AccountTransferWorkflow.php:37
      3. the failure "account closed" of MoneyTransfer.deposit
         -> the workflow fails: account closed
  holds         DebitHasCreditApplies

2 checks: 1 hold, 1 violated, 0 undetermined, 0 vacuous, 0 errors
```
