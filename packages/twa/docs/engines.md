# Engines

`twa check` has two engines. They use the same options, the same rules and the same outcomes.

- **model**: the converter makes a TLA+ model, and `everystate` examines it. Each run of `everystate`
  has one thread (`-workers 1`). When a run needs more memory than its limit from `memory`, the check gets the
  verdict `undetermined`. `twa audit` checks some workflows at
  the same time, and these runs divide the total memory of `--memory`, see [Check a whole project](audit.md#check-a-whole-project).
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
- **run**: the tool runs the workflow in the real PHP SDK worker without a server. It starts each sequence of event
  batches from the beginning and examines the state after each workflow task. The batches follow the rule of the model:
  the order of the RoadRunner plugin, `batchSize`, `maxMessages`, the cancellation, the lost attempts with the retry limit
  of the stub, `maxOperations` and the argument tuples.

The choice of the engine:

- `check`, `test` and `audit` use the model engine. The run engine starts only when you ask for it: with
  `"engine": "run"` in the options of `check`, or with `--run` of `test`. `audit` never starts it. `replay` always
  runs the workflow code, because its task is to send a trace to the real worker.
- A construct that the converter does not know is an error of the model engine. The tool does not change the engine
  by itself.
- `twa` without `check` makes only the model.
- Each distinct [case](rules.md#cases) gets one search.

A refusal of the converter names the file and the line. Then one more sentence tells what to do:

| Refusal | Action |
|---|---|
| A PHP construct that the converter does not know | `To check this code, give the option "engine": "run".` |
| A missing or wrong value in `arguments`, `signals`, `updates`, `results` or `failures` | `Give the option ...` with the option and its JSON shape, for example `"arguments" with a value for $x, for example "arguments": [<value>]` |
| A value without a declared type, an array without a declared item type, an activity ID that a foreign builder makes | `Write ... in its place, because the tool reads that construct.` with the construct, for example `an activity stub from Workflow::newActivityStub()` |
| A class that PHP cannot load: a method with `yield` and a return type such as `void`, or a parameter type that is different from the type in the interface | `Declare the return type \Generator.` or `Declare the same parameter type, or import the class with use.` |
| A call on a class or `new` of a class that has no source in the project, with an argument that is not data | `Run composer install so that vendor/composer/installed.json lists its package, or add its source to autoload in composer.json.` |
| `new` of a `Temporal\` class in a project without the Temporal PHP SDK in `vendor` | `Run composer install in the project directory, so that vendor contains the package temporal/sdk.` The reason is `The project has no Temporal PHP SDK, so the class <class> does not exist` |
| A call on the result of a method that returns a class with no source in the project | The same `Run composer install ...` sentence. |
| Another read of a value that the model does not know, for example a call of a method on it | The action of the source of the value: the sentences in this table for a class, a function or a method without source or return type, else `To check this code, give the option "engine": "run".` |
| A call on the result of a method that has no return type | `Declare a return type that names the class of the value.` |
| A Nexus endpoint or a Nexus service that is not constant | `The tool cannot check this construct yet.` |
| A loop that never ends | `The workflow task does not end, because the condition is always true and the body does nothing.` |
| `Workflow::isReplaying()` that is not only for the logger, in `compatible` and `conform` | `The tool cannot check this construct yet.` |

The model engine refuses a name or a text that is not valid UTF-8 with `Unsupported text that is not valid UTF-8`. This
includes a text that an escape such as `"\xFF"` makes. A statement gets the refusal when the model reaches it. A
declaration outside the method bodies of a class, for example a property name, refuses the whole class. A docblock that
is not valid UTF-8 counts as absent.

The model engine refuses a name or a text that is not valid UTF-8 with `Unsupported text that is not valid UTF-8`. This
includes a text that an escape such as `"\xFF"` makes. A statement gets the refusal when the model reaches it. A
declaration outside the method bodies of a class, for example a property name, refuses the whole class. A docblock that
is not valid UTF-8 counts as absent.

Both engines refuse an interface, an abstract class, an enum or a trait as the workflow class with exit code 2. The
message names up to six concrete workflow classes of the project that implement, extend or use it. As in the SDK, a
class with `#[WorkflowMethod]` on more than one method is refused. The SDK skips a static or non-public workflow method.
When no other workflow method is left, the tool refuses the class, because the SDK cannot start it.

The run engine:

- needs the program `php` on PATH. Without it, `replay` and `check` with `"engine": "run"` stop with exit code 2 and
  `The tool needs PHP to run the workflow code, but the program php is not on PATH. Install PHP 8.2 or later and put the program php on PATH.`
  `test --run` gives this text as the error of each test that needs the run engine.
- needs `temporal/sdk` 2.22 or later in the `vendor` of the project, because the worker uses internals of this version.
  With an older version, `replay` and `check` with `"engine": "run"` stop with exit code 2 and
  `The PHP worker of the tool needs temporal/sdk 2.22 or later, but the project has no temporal/sdk or an older one. Install the version of temporal/sdk that this package belongs to.`
  `test --run` gives this text as the error of each test that needs the run engine. The model engine does not load the
  SDK of the project. Its semantics are those of `temporal/sdk` 2.22 for each project.
  The tool refuses a project whose `temporal/sdk` gives the result of an activity call and not a promise, for example a
  fork that waits in the call: `The temporal/sdk of the project gives the result of an activity call and not a promise. The tool has the rules of the official temporal/sdk, where the call gives a promise. Install the official temporal/sdk.`
- loads the project with the `vendor/autoload.php` of the project. The worker script is in `php/worker`. The binary
  contains a copy of it and writes the copy into a temporary directory. When the autoloader does not find the workflow
  class, the run stops with `The autoloader of the project does not find the class <class>. Check the autoload paths in composer.json.`
- replays each task it has already explored on the same path. It uses the saved side effect values in order.
  Only a new task runs the side effect callbacks.
- reads the reports of the worker from the file descriptor 3. The tool discards the standard output of the workflow
  code. The standard error goes to a file, and the tool shows it only when the worker stops.
- gives the arguments, the messages and the results to the SDK as JSON. The SDK converts them to the types of the
  handler, for example to an object. For a `Temporal\DataConverter\Bytes` type the value must be a string. For a
  protobuf message type the value must be the JSON form of the message. Otherwise the run stops with
  `The value of the type <class> must be a string` or `The value of the type <class> must be the JSON form of the message: <reason>`.
- gives each call of an activity without `results` one value of the return type that the call asks: `null` for
  `void`, `true` and `false` for `bool`, `true` for `true`, `false` for `false`, `1` for `int`, `1.0` for `float`, the name of the activity for `string`, `[]` for `array`. For a class of the project it gives the
  same JSON object as the model engine. For another return type, for example `Bytes` or a protobuf message, the run
  stops with `The activity <name> needs a result in the options. Give the option "results": {"<name>": [<result>]}.`
- does not run a local activity. It answers the call from the options, in a batch of its own.
- answers a timer without a payload, as the RoadRunner plugin does. A trace shows this answer as `[]`.
- answers a timer of zero duration in the same workflow task, as the Go SDK of the RoadRunner plugin does: the
  answer comes in the next frame, and the timer is not an operation. A timer of a negative duration fails at once
  with `negative duration provided <duration>`. This rule applies also to the timer of `Workflow::awaitWithTimeout`.
- answers `Workflow::getVersion` in the worker with the first maximum version of each change ID. The request goes
  through the scope first, thus a cancelled scope rejects it with a `CanceledFailure`, as in the SDK.
- gives a parameter of the type `float` without a value in `arguments` its default as a float.
- runs a Nexus operation as an operation with the name of the Nexus operation. `maxOperations` counts it one time. The
  result or the failure comes from `results` and `failures`. See [Nexus operations](#nexus-operations).
  A Nexus operation without `results` stops the run with `Set the results of <name>. Give the option "results": {"<name>": [<result>]}.`
- gives a child workflow without `results` the default results of the model engine, from the declared type of the
  child. When the converter cannot convert the workflow, or the type has no default result, the run stops with
  `Set the results of <name>. Give the option "results": {"<name>": [<result>]}.` When the child has no declared type,
  the run engine also says to add `#[ReturnType]`, because without it the SDK gives the result with no type.
- reads after each workflow task the commands, the status, the result, the public and private properties of the
  workflow object, the received messages and the running handlers.
- asks after each workflow task each query of the rules, unless the run is stuck. The worker forks, and the copy runs
  the query as the RoadRunner plugin sends it: one `InvokeQuery` in its own batch. Thus the query does not change the run.
- examines at most 20000 runs per search. A check that the search did not decide then gets the verdict `undetermined` with the
  message `The search stops after 20000 paths.`. A violation or a state that the search found before the limit stays.
- stops with the error `The workflow task does not end.` when a workflow task uses 5 seconds of worker CPU time or reaches 300 seconds of wall time.
- stops the worker at the end of the check. When the worker and its children do not end 2 seconds after the stop, the tool kills them and gives its normal report.
- does not start the next run after continue-as-new. The run ends with the status `continued`.
- acknowledges the search attribute, typed search attribute and memo commands. The trace shows them with their values.
- knows the operations that a run starts, that `results` and `failures` name, and, when the converter converts the
  workflow, each activity and child workflow of the model. `StandardStarts_<name>` exists only for these operations.
  Thus when the converter cannot convert the workflow, an operation that no run starts and the options do not name
  has no `StandardStarts_<name>`. After a complete search that the bound did not stop, a rule with another operation name stops with the error
  `No run starts the operation <name> and the options do not name it.`.

The run engine stops with an error in these conditions:

| Condition | Error |
|---|---|
| Another command that needs the server | `The run engine does not run the command <name>.` |
| A signal or update name of a query | `The run engine does not run the query <name>` |
| `invariants` or `properties` | `The run engine does not check the formula <name>. Write it as a rule.` |
| `batchSize` 0 | `The option "batchSize" must be an integer of 1 or more. Example: {"batchSize": 1}` |

The two engines give the rules this meaning:

- See [Rules](rules.md#rules) for replies, optional events and the `step` rule. A run cannot lose an attempt after it ends.
  See [Standard checks](rules.md#standard-checks) for the assumptions of `StandardFinishes`.
- The run engine does not have `StandardAwaitsAreYielded`, `StandardCompensationsAllStart` and `StandardCleanupRunsAfterCancel`.
- `maxOperations` counts a child workflow one time.
- A failed `Applies` or `Reaches` check with `maxOperations` is `undetermined` when the bound stopped a run, and
  `vacuous` when the bound stopped no run.
- A check without a violation with `maxOperations` is `undetermined` when the bound stopped a run, and `holds` when the
  bound stopped no run.
- The model does not know some values, for example the result of `Workflow::sideEffect()`. A rule
  that compares such a value stops the model with the error
  `The rule <name> compares a value that the model does not know: <value>. The value comes from <source line> in <file>:<line>. To check this rule, give the option "engine": "run".`
  The run engine has the real value and gives a verdict.

## Nexus operations

The two engines give a Nexus operation the same replies:

- An asynchronous start gives a handle with the token `token-<id>`. The result or the failure comes later.
- A synchronous start gives a handle with the token `null`. The result comes in the same workflow task.
- A failed start gives the start and the operation the same `NexusOperationFailure`. Its previous error is the
  failure from `failures`.

The option `cancellationType` sets the replies after a cancel:

| Cancellation type | Replies after a cancel |
|---|---|
| `Abandon` | No reply. The SDK rejects the operation at once. |
| `TryCancel` | A `CanceledFailure` at the start of the next workflow task. No result comes later. |
| `WaitRequested` | The result, the failure or a `CanceledFailure`, in a later workflow task. |
| `WaitCompleted`, `Unspecified` | The result, the failure or a failure with a `CanceledFailure` as its previous error, in a later workflow task. |

- A cancel in the workflow task that starts the operation gives a `CanceledFailure` at once, except for `Abandon`.
- With `Abandon`, a cancel before the start reply leaves `start()`, `execute()` and a call on a typed stub without a
  reply. The workflow waits until its timeout. A run on a Temporal server confirmed this. The timeouts of the operation
  do not end the wait.
- A call with `Abandon` in a cancelled scope throws a `CanceledFailure`, and the operation starts.
- The engines do not show the RoadRunner error `undefined response`. It occurs when a cancel of the workflow and the
  completion of a Nexus operation come in one workflow task.

## Replay a trace

```bash
twa replay [--check <name>] <project> <workflow class> <outcome file> [<options.json>]
```

The command runs the workflow code in the real PHP SDK worker of the run engine. It does not search. It sends the
batches of the trace one after the other and prints for each workflow task the batch, the commands of the worker and
the observed state of the workflow object, then the end status.

- The file is one outcome of `check` with a trace that is not empty, or the whole output of `check`. An outcome of the
  model engine replays too. The file `/dev/stdin` reads the outcome from standard input, for example
  `twa check tests/php 'App\TripBookingWorkflow' target/trip options.json | twa replay --check NeverFails tests/php 'App\TripBookingWorkflow' /dev/stdin options.json`.
- `--check <name>` replays the outcome of the check `<name>` in the list. Without `--check`, the command replays the only
  outcome of the list that has a trace. Each other list stops the command with exit code 2:
  - with more than one outcome with a trace:
    `The file contains <n> outcomes with a trace. Give --check <name>. Outcomes with a trace: <A>, <B>.`
  - with `--check` and no outcome of that check:
    `The file has no outcome of the check <name>. Give --check <name>. Outcomes with a trace: <A>, <B>.`
  - with no outcome that has a trace:
    `No outcome of the file has a trace, because a check that holds and a check that finds no run have no trace. Check a rule that a run breaks, and give its outcome.`
    With `--check`, the message starts with `The file has no outcome of the check <name>.`
  The output of `check` has one outcome for each check name, so the check name selects one outcome.
- Some outcomes have an empty trace. A violated existence check, for example `reachable` or `StandardCanFinish`, has
  no trace, because no run reaches the state that the check looks for. A check that holds has no trace either. For
  such an outcome the command stops with exit code 2 and
  `The outcome <check> has no trace, because <reason>. Give an outcome that has a trace.` The reason of a violated
  check comes from its key `unreached`. A violated outcome without `unreached` gets no reason:
  `The outcome <check> has no trace. Give an outcome that has a trace.`
- The command reads the outcome into the type that `check` writes. A key with a value of a wrong type, a step of the
  trace that is not an object with `status`, `events` and `commands`, an unknown event name or an unknown command name
  stops the command with exit code 2 before PHP starts. The message names the key and what the tool expects, for example
  ``The key trace[1].events[0].event of the outcome is not valid: unknown variant `fire`, expected one of `start`, `signal`, `update`, `cancel`, `reply`, `lost`. Give one outcome of `check` whose trace is not empty.``
  A key that the type does not have is ignored.
- Another input stops the command with exit code 2: an outcome without a trace, or a value that is not an object. The message tells what is wrong and ends with
  ``Give one outcome of `check` whose trace is not empty.``
- If the `class` of the outcome is not the class of the command, the command stops with exit code 2 and
  `The outcome belongs to the class <A>, not to the class <B>. Give the class <A>.` An outcome without `class` replays as before.
- A `class` that is not a text or is an empty text stops the command with exit code 2 and
  `The key class of the outcome is not a text with a class name. Give the name of the workflow class, for example "class": "<B>".`
- The trace gives the values of the run. The command does not take them from the options or from the default world:
  - The `arguments` of the start event are the start arguments. `check` writes them when the option `"arguments"` is one
    list, and `audit` writes them when it tries more than one list. The printed start line shows them. The option
    `"arguments"` does not change them.
  - The messages of the signal and update events and the results and failures of the reply events.
  - `"old": true` in the start event: each `getVersion()` call returns its minimum version.
  - The side effect values of a trace of the run engine. The model engine writes `{"constant": "Opaque"}` for a value
    that it does not know, so for its traces the worker makes the side effect values itself.
- A start event without `arguments` comes from a check without the option `"arguments"`. It takes the arguments of the
  default world.
- A trace with a `choice` event stops the command with exit code 2, because the PHP code needs real data. The message
  names each choice and the option that gives the data. Give it, check again, and replay the new trace.
- Give the options file of the check when the start event has the name of a tuple of the option `"arguments"`, or when
  the check has the option `flags`.
- When the worker sends other commands than the trace, the command prints
  `The real worker sends other commands in the workflow task <n>.` with the commands of the trace and of the worker.
  For a trace of the model engine, this is a defect of the model.
- Exit code 0 means that the commands match. Exit code 1 means that they differ. Exit code 2 means an error.
