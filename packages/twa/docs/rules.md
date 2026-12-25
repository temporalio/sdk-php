# Rules

`rules` is an object. Each key is the name of a rule. Each value is one rule:

| Rule | The rule holds when |
|---|---|
| `{"always": E}` | `E` holds in each state |
| `{"never": E}` | `E` holds in no state |
| `{"when": {"condition": C, "then": E}}` | `E` holds in each state where `C` holds |
| `{"eventually": E}` | each run gets to a state where `E` holds |
| `{"leadsTo": {"from": F, "to": E}}` | whenever `F` holds, `E` holds in that state or a later state |
| `{"reachable": E}` | at least one run reaches a state where `E` holds |
| `{"step": {"from": F, "to": E}}` | each workflow task that starts with `F` true ends with `E` true |

- A `when`, `leadsTo` or `step` rule also checks that its condition holds in some state (the check `<rule>Applies`).
- A `step` rule checks only workflow tasks. It skips lost attempts and idle steps.
  The `from` state includes any lost attempts before the task. The rule has this TLA+ form:
  `[][(F) /\ ~Runtime!Holds(batch', {"lost"}) => (E)']_(DeliveryProgress(state))`.
- The environment must start the workflow. If the run stays open and within the bound, the environment must eventually
  deliver a reply when replies stay available. Signals, updates, cancellation and lost attempts are optional.
  A wait breaks `eventually` or `leadsTo` only if a goal remains unmet forever. Use the message as the condition,
  for example `{"leadsTo": {"from": {"greater": [{"received": "exit"}, {"value": 0}]}, "to": "finished"}}`.

An operation expression counts the commands that the workflow sends. `{"calls": N}`, `{"started": N}` and
`{"calledWith": ...}` hold when the workflow dispatches the operation, before its reply. A dispatched compensation, for
example `release(7)` in a saga, does not prove that the compensation succeeded. Use `{"completed": N}` or a rule on the
result to require the success of the compensation, and give the option `failures` to examine the runs where the
compensation fails.

An expression is one of these objects:

| Expression | Value |
|---|---|
| `{"status": S}`, `"finished"` | the status of the run is `S`, the run finished |
| `"cancelRequested"` | the run got a cancellation request. It needs `"cancellable": true`. Use it for a sentence such as "after the customer cancels, the workflow takes no money": `{"step": {"from": {"and": ["cancelRequested", {"not": {"started": "charge"}}]}, "to": {"not": {"started": "charge"}}}}` |
| `{"started": N}`, `{"completed": N}`, `{"failed": N}`, `{"cancelled": N}` | some operation with the name `N` started, completed, failed, got a cancellation |
| `{"open": N}` | some operation with the name `N` has no result yet |
| `{"executed": N}` | the number of successful replies and lost attempts for operations with the name `N` |
| `{"calls": N}` | the number of operations with the name `N` |
| `{"calledWith": {"name": N, "arguments": [...]}}` | some operation with the name `N` has these arguments. It is `{"started": {"name": N, "arguments": [...]}}` |
| `{"received": M}` | the number of signals or updates with the name `M` that the workflow received |
| `{"sentSignals": M}` | the number of signals with the name `M` that the workflow sent to a child workflow or to an external workflow. `M` can also be `{"name": M, "arguments": [...], "child": T}` or `{"name": M, "workflow": W}`: `child` selects a child workflow of the type `T`, `workflow` selects an external workflow with the workflow ID `W`. `arguments` is optional here |
| `{"acceptedUpdates": U}`, `{"rejectedUpdates": U}`, `{"completedUpdates": U}`, `{"failedUpdates": U}` | the number of updates with the name `U` that the workflow accepted, that the workflow rejected, that completed, that failed. An accepted update can complete or fail later. The workflow rejects an update when the validator throws, or when the SDK cannot convert an argument to the parameter type of the update method. The SDK converts the arguments before it calls the validator, also for an update without a validator. The converter refuses such an argument, for example `The type int does not accept the type string` |
| `{"updateResults": {"name": U, "result": V}}` | the number of completed updates with the name `U` and the result `V`. It can also have `"arguments": [...]` |
| `{"result": [...]}`, `{"property": [...]}` | a part of the result, a property of the workflow object |
| `{"continuation": [...]}` | an argument of continue-as-new. The first key is the index of the argument, for example `["0"]` |
| `{"query": Q}` | the result of the query with the name `Q`. `Q` can also be `{"name": Q, "arguments": [...]}` |
| `{"value": V}` | a JSON value |
| `{"oneOf": [A, B, C]}` | `A` is equal to `B` or to `C` |
| `{"equals": [A, B]}`, `{"less": [A, B]}`, `{"greater": [A, B]}`, `{"not": A}`, `{"and": [...]}`, `{"or": [...]}`, `{"implies": [A, B]}` | the operators |

- An operation is an activity or a child workflow. `N` is the name of its type. An unknown name stops the conversion.
- `N`, `M` and `U` can also be `{"name": N, "arguments": [...]}`. The expression then looks only at the operations or
  messages with this name and these arguments, for example
  `{"calls": {"name": "withdraw", "arguments": [{"any": true}, "ref-1", {"any": true}]}}`.
- `{"any": true}` in an argument list or as the result of `updateResults` fits each value, also a value that the model
  does not know, for example the result of `Workflow::sideEffect()`. Only `{"any": true}` fits such a value. A comparison
  or an exact argument on a value that the model does not know stops the check with the error
  `The rule <name> compares a value that the model does not know: <value>. The value comes from <source line> in <file>:<line>.` The `<value>` is the JSON of the part of the rule, for example
  `{"property":["time"]}`, or the arguments of the operation. The second sentence names the PHP line that made the
  value: the assignment of the property, the return of the workflow method, or the value that goes into the arguments
  of the operation, also through a local variable. Without such a line, for example for a query or the result of an
  update, the message has no second sentence.
- An unknown update name stops the conversion with `The workflow has no update <name>`.
- A path goes into a PHP array by its keys (`["0"]` for the first item of a list), into an object, and into
  an object in an array or in a property, at each depth. A key does not have to be an identifier, for example `"a-b"`.
- A property that the class of the object does not declare stops the conversion with `The workflow has no property <name>`.
- A `reachable` rule that fails without a bound names each signal and each update that the world does not deliver,
  for example `The world permits no signal exit. Give the option "signals": {"exit": [[...]]} with one list of arguments for each delivery, for example [[]] for one delivery with no arguments.`
- A comparison on a path of `result` or `property` that does not exist is false. Thus `{"not": {"equals": [...]}}` on it is true.
- `sentSignals` counts each `SignalExternalWorkflow` command: a `signal()` call or a signal method on a child stub,
  and `signal()` on an external stub. When the workflow sent no such signal, the value is 0, not a missing value.
  The tool does not check the name, thus a name that no workflow sends also gives 0.
- The operation expressions (`started`, `calls`, `executed` and the others) do not see a sent signal. A sent signal
  name in such an expression stops the conversion with `The workflow has no activity or child workflow <name>`.
  This rule holds for `tests/php/workflows/ParentWorkflow.php` with `"arguments": ["Ann"]` and
  `"results": {"Child": ["done"]}`:
  `{"when": {"condition": {"status": "completed"}, "then": {"equals": [{"sentSignals": {"name": "unblock", "arguments": ["go"]}}, {"value": 1}]}}}`.
- A `continuation` value exists only when the run has the status `continued`. A comparison on it in another run is false.
  A path that does not start with the index of an argument stops the conversion with
  `The path of a continuation starts with the index of an argument.`.
  This rule holds for `tests/php/workflows/ContinueAsNewWorkflow.php` with `"arguments": [1, 2]`:
  `{"when": {"condition": {"status": "continued"}, "then": {"equals": [{"continuation": ["0"]}, {"value": 2}]}}}`.
- A query has a result after each workflow task while the run is open and after the run ends. It has no result before
  the first workflow task and in a run that is stuck. A comparison on a query without a result is false.
  The model computes the query method from the state.
  The answer does not change the state of the run. A PHP `\Error` in the query gives no result and violates
  `StandardNoPhpError`.
- An unknown query name stops the conversion with `The workflow has no query <name>.`. The converter refuses a query
  that sends a command, yields or writes a property with
  `The query <name> has an effect, for example a command, a yield or a write to a property`, and a query with an
  object argument.
  This rule holds:
  `{"when": {"condition": {"status": "completed"}, "then": {"equals": [{"query": "count"}, {"value": 2}]}}}`
  with `"signals": {"add": [[]]}` and `"maxMessages": 2` for `tests/php/workflows/Query/CounterWorkflow.php`.
- The state keeps the number of received messages only when a rule of the model uses `received`, and only for the names
  and argument lists of these rules. It keeps the updates and their outcomes only when a rule of the model uses an update
  expression. It keeps the query results only when a rule of the model uses `query`, and only for the names and argument
  lists of these rules. A query result is a function of the other parts of the state, thus it adds no distinct state.
  Without such a rule, the model and its states are the same as without the expressions.

`twa check` gives one outcome for each check:

| Key | Value |
|---|---|
| `class` | the declared name of the workflow class. Each outcome of `check`, `test` and `audit` has it as the first key |
| `rule`, `check` | the name of the rule and the name of the check, for example `Deposits` and `DepositsApplies` |
| `passed` | `true` when the verdict is `holds` |
| `verdict` | `holds`, `violated`, `possible`, `vacuous`, `undetermined` or `error` |
| `message` | the reason when the check does not pass |
| `values` | for a check that does not pass: each value of the rule in the last state of the trace, for example `"status = failed"`. A value that the model does not know is `unknown`. An initial violation has `values` and an empty `trace` |
| `unreached` | for a `reachable`, `eventually` or `leadsTo` rule that does not pass: the part of the rule that never becomes true |
| `trace` | the steps that show a violation. A command gets `at` with the PHP lines that send it, as `path:line` relative to the project. A command without a known line has no `at`. An initial violation or a failed search for a state gives `[]` |
| `loop` | if the trace has a loop, the index of its first step. If this is the last index, the last step repeats forever |
| `assumptions` | each assumption that the model makes in place of code that it does not know, for example an operation on an unknown value or a retry limit that is not constant. `--text` shows them once under `Assumptions:`, and `audit` gives them for each class. Without an assumption there is no field |
| `libraryCalls` | each library call that the model did not run, as `call`, `file` and `line`. See [Model](model.md#model) for the assumption about them. `--text` shows them once under `The model did not run these library calls.` Without such a call there is no field |

| Verdict | Meaning |
|---|---|
| `holds` | the check passes in the world of the options, with the bounds and the assumptions of the report. See [What a verdict claims](#what-a-verdict-claims) |
| `violated` | a run breaks the rule or no run satisfies an existence check such as `reachable` or `StandardCanFinish` |
| `possible` | a run breaks the rule or satisfies the existence check, and this run makes a [choice](model.md#unknown-conditions) on data that the model does not know, or needs an [assumed failure](model.md#failures-of-operations) of an activity. The tool found no proof that the same result occurs for each answer and without the failure. `passed` is `false`. The outcome has the trace, and the message names each choice and the option that gives the data |
| `vacuous` | the condition of a `when`, `leadsTo` or `step` rule never holds, or the goal of a bounded rule holds in no state (`<rule>Reaches`). With `maxOperations`, the bound stops no run. The check fails: `passed` is `false` and the exit code is 1. The message names the condition and the options that can make it hold, for example `The condition of the rule FailedRunWithdraws never holds: {"status":"failed"}. Give the options that make it hold: "signals", "failures", "results" or "cancellable" for more events, or a larger "maxOperations".` |
| `undetermined` | the bound hides the answer: the check `<rule>Applies`, `<rule>Reaches`, a `reachable` rule, `StandardCanFinish` or `StandardStarts_<name>` fails, and the bound stops a run. Or another check finds no violation, and the bound stops a run. The bound is `maxOperations` or the [bound of a loop on unknown data](model.md#unknown-conditions). Or the run of the model checker passed the limit of `seconds` or `memory`. The path limit can also prevent a decision. A run that is open after `maxMessages` messages and an assumption about a PHP error also give this verdict, see [What a verdict claims](#what-a-verdict-claims) |
| `error` | the check stops with an error that belongs to it, for example `The rule <name> compares a value that the model does not know: <value>. The value comes from <source line> in <file>:<line>.` The message is the error |

### What a verdict claims

A verdict is a claim about the world of the options, not about each possible run of the program. This table gives the claim:

| What the check looks for | No run shows it | A run shows it for [each answer](model.md#unknown-conditions) on unknown data | A run shows it only with a [choice](model.md#unknown-conditions) |
|---|---|---|---|
| a run that breaks the check: `always`, `never`, `when`, `step`, `eventually`, `leadsTo`, `StandardFinishes`, `StandardNo...`, `StandardHandlersFinishAtTheEnd` | `holds` | `violated` | `possible` |
| a run that satisfies the check: `reachable`, `StandardCanFinish`, `StandardStarts_<name>` | `violated` | `holds` | `possible` |
| a run that satisfies the condition or the goal of a rule: `<rule>Applies`, `<rule>Reaches` | `vacuous` | `holds` | `possible` |

"No run shows it" is a weaker claim when the model does not contain each run. The report gives the reason beside the verdict:

| Reason | Effect on "no run shows it" |
|---|---|
| `maxOperations` stops a run, or the time, memory or path limit stops the search | `undetermined` for each check |
| the [bound of a loop on unknown data](model.md#unknown-conditions) stops a run at the third round | `undetermined` for each check. `assumptions` names the loop |
| a run is open after `maxMessages` messages and can only wait for one more message | `undetermined` for `StandardCanFinish`, and for `StandardFinishes` when the second search does not give `holds` (see [Standard checks](#standard-checks)). Each other check tells about runs with at most `maxMessages` messages |
| a run gets to an operation of the workflow code on an unknown value or to code of the project that the model skips, and the model assumes that it raises no PHP error | `undetermined` for `StandardNoPhpError`, and the message names each such code as a condition of the answer. Each other check keeps its verdict under this assumption. `assumptions` names it |

A lost attempt of an activity with a retry limit that the tool does not know is a choice.
A violation is a run of the model. The world decides which events occur, so make sure that the server can give this order of events.

### Standard checks

`"standard": true` adds checks that need no rule.

- `check` with no `rules`, no `invariants`, no `properties` and no `standard` option runs the standard checks, as with
  `"standard": true`. Thus a check without an options file gives the standard checks too.
- Without the option `failures`, no operation fails. A compensation or a `catch` block then never starts. Thus a
  `StandardStarts_<name>` check that finds no run is `undetermined`, not `violated`. Give `failures`, also an empty
  object, to get `violated`. For example, `twa check --text tests/php 'App\TripBookingWorkflow' target/trip`
  without an options file gives:

  ```text
    undetermined  StandardStarts_cancelCar: No run starts cancelCar in a world without failures. Give the option "failures", for example {"failures": {"reserveCar": ["failed"], "bookHotel": ["failed"], "bookFlight": ["failed"]}}, or run `twa audit`, which gives a failure to each operation.
  ```
- `"standard": false` with no rule gives no check. This is an error of the options with exit code 2:
  `The options give no check. Give a rule, or remove the option "standard": false.`
- `twa` without `check` only makes the model of the options. It does not add the standard checks.

Each check gives a normal outcome:

| Check | It passes when | Message |
|---|---|---|
| `StandardCanFinish` | some run finishes | `No run of the workflow finishes.` When a run stays open after `maxMessages` messages, the verdict is `undetermined`: `No run of the workflow finishes before the bound maxMessages = 2 stopped a run. A larger maxMessages helps only when a fixed number of messages ends the run.` |
| `StandardFinishes` | each run finishes when each signal and update that the world allows arrives. A cancellation and a lost attempt do not have to occur. When no run breaks this and a run stays open after it got `maxMessages` messages in a world with signals or updates, and the options do not contain `maxMessages`, the tool makes a second search for this check. In it each message of the world arrives at least one time. When each run finishes, the verdict is `holds`. In the other cases the verdict is `undetermined`: `A run is still open after the bound maxMessages = 2 stopped the messages. A larger maxMessages helps only when a fixed number of messages ends the run.` | `A run of the workflow does not finish when each signal and update of the world arrives.` |
| `StandardNoOpenOperationAtTheEnd` | no run finishes with an open operation: an activity, a child workflow, a Nexus operation or a signal to a different workflow. An open timer does not count, because it has no effect after the end of the run. [`lint`](determinism.md) reports a timer that no code waits for. A child workflow with `ParentClosePolicy::Abandon` that started is not an open operation, because it continues without its parent. A child workflow that did not start before the end is an open operation | `A run finishes with an open operation.` |
| `StandardNoPhpError` | no run gets the status `stuck`, and PHP raises no `\Error` that leaves a workflow method, a handler or a query, and the workflow makes no wrong call of a typed stub: a call of a method that the stub does not have, or a call with too few, too many or conflicting arguments, see [Model](model.md#model). The check reports a wrong call also when the workflow catches its exception. The outcome shows the class, the message and the file and line of the first error, for example `PHP error = TypeError: Cannot assign string to property App\Order::$count of type int at src/Order.php:18` | `PHP raises an error in the workflow code.` When no run raises an error and a run gets to code that the model does not know, the verdict is `undetermined`: `No run raises a PHP error that the model knows. The check holds if the call of array_chunk() in ChunkWorkflow.php:20 raises no PHP error.` The message gives each assumption of the model about a PHP error |
| `StandardHandlersFinishAtTheEnd` | no run finishes while a signal or update handler runs. A handler with `HandlerUnfinishedPolicy::Abandon` does not count | `A run finishes while a handler is still running.` |
| `StandardStarts_<name>` | some run starts the activity or child workflow `<name>`. `<name>` is the name as the PHP code writes it | `No run starts <name>.` Without the option `failures` the verdict is `undetermined`: ``No run starts <name> in a world without failures. Give the option "failures", for example {"failures": {"<A>": ["failed"], "<B>": ["failed"]}}, or run `twa audit`, which gives a failure to each operation.`` `<A>`, `<B>` are the operations that a run starts in the world. A failure of each of them can start a compensation or a `catch` block |
| `StandardAwaitsAreYielded` | no run completes or continues as new while no code waits for a pending promise of `Workflow::await()` or `Workflow::awaitWithTimeout()` | `A run finishes, but no code waits for the promise of Workflow::await() or Workflow::awaitWithTimeout().` |
| `StandardCompensationsAllStart` | no run finishes after a `Saga` skipped a compensation because a compensation before it failed | `A compensation fails, and the Saga does not start the compensations after it. Call Saga::setContinueWithError(true).` |
| `StandardFinishesAfterCancel` | each run finishes after a cancellation request. The status is free: `completed`, `failed`, `cancelled` and `continued` pass. No message has to arrive | `A run of the workflow does not finish after a cancellation request.` |
| `StandardCleanupRunsAfterCancel` | no run fails or is cancelled with the error of a command in a `catch` or `finally` body that a cancelled scope rejects, after this code caught the cancellation | `A cancelled scope rejects the command at <file>:<line>, and the workflow ends with this error. Start the cleanup in Workflow::asyncDetached().` |

The last four checks exist only when they can say something:

- `StandardAwaitsAreYielded` exists when the code of the model calls `await` or `awaitWithTimeout`. A promise in
  `Promise::any`, `Promise::race`, `Promise::all`, `then` or a variable that some code yields has a reader. `lint`
  finds the same defect in a class that the converter refuses, see [`dropped promise`](determinism.md#dropped-promise).
- `StandardCompensationsAllStart` exists when the workflow calls `Saga::compensate()`. It needs a failure of a
  compensation in `failures`. `Saga::setContinueWithError(true)` and `Saga::setParallelCompensation(true)` pass.
- `StandardFinishesAfterCancel` exists with `"cancellable": true`. `StandardCleanupRunsAfterCancel` exists with
  `"cancellable": true` when a `catch` or `finally` body starts an operation. A cancellation
  cancels the scope of the workflow method. Each later command in this scope throws a `CanceledFailure` and does not
  start. `Workflow::asyncDetached` makes a scope that the cancellation does not reach. Code that catches the
  `CanceledFailure` of the rejected command and goes on passes.
- A loop that catches each `CanceledFailure` and waits again never leaves the workflow task, because a cancelled scope
  rejects each wait at once. `StandardFinishesAfterCancel` then has the verdict `error` with the text
  `exceeded the maximum recursion depth`.
- A cancellation request in the same workflow task as `start` can reach a workflow method that already returned. The
  SDK then removes its own `CompleteWorkflow` command from the queue, and the run stays open. It occurs on a real server
  when a client starts and cancels a workflow before a worker takes the first task. `StandardFinishesAfterCancel` is
  `violated` for such a run, because this is what the SDK does. When each run that breaks the check is of this kind, the
  message has a second sentence: `The cause is not in the workflow: its method ends, but the PHP SDK removes the completion
  when a cancellation request is in the same workflow task, and the run stays open.` When a different run also breaks the
  check, the trace shows that run, and the message has no second sentence. A cancellation request after the end of the
  run has no effect.

With `maxOperations`, a check that finds no violation is `undetermined` when the bound stops a run, see
[Limits of a run](usage.md#limits-of-a-run). `StandardCanFinish` and `StandardStarts_<name>` keep `holds` when a run before the bound
finishes or starts the operation.

In `audit`, `StandardFinishes` also holds for a workflow that only a cancellation ends, see [audit.md](audit.md).

`StandardFinishes` assumes that each signal and update arrives: its TLA+ form is
`([]<>~CanDeliver \/ []<><<HasDelivered>>_(DeliveryProgress(state))) => (<>(...) \/ <>[](...))`. The first part is the weak
fairness of the delivery of a batch without a cancellation. It is not a `WF_` formula, because the checker then compares two
whole states. The checker stops with an error when one field holds a text in one state and an object in the other state.
In `audit`, a class that the first round does not decide has no such formula. The tool searches the closed graph of the
states, and a loop with a way out gives an entry in `assumptions`. See decision 37 in [design.md](design.md).
`DeliveryProgress(state)` is the part of the state that each delivery changes. Use it as the subscript in your own `properties`.
A rule name must not be equal to the name of a standard check, also with `"standard": {"given": {...}}`.

For `"standard": {"given": {...}}`, see [Standard checks of a rule file](rule-files.md#standard-checks) and [Cases](#cases).

## Cases

`given` next to the kind of a rule gives the case of the rule. A case removes alternatives from the options.
A rule without `given` runs on all the options.

```json
{
    "arguments": { "small": ["A", "B", "ref", 10], "large": ["A", "B", "ref", 1000000]},
    "failures": { "deposit": ["closed"]},
    "lostAttempts": 1,
    "rules": {
        "FailedRunWithdrawsOnce": {
            "given": { "arguments": ["small"], "lostAttempts": 0 },
            "when": { "condition": { "status": "failed"}, "then": { "equals": [{ "executed": "withdraw"}, { "value": 1 }]} }
        }
    }
}
```

| Key | Value |
|---|---|
| `arguments` | the names of some argument lists |
| `results`, `failures` | some values of each named activity or child workflow. Remove each result only when the case keeps a failure of the activity |
| `signals`, `updates` | some argument lists of each named message |
| `cancellable` | `false`, or `true` if the world already allows cancellation |
| `maxMessages`, `batchSize`, `lostAttempts`, `maxOperations` | a value that is not larger |

- An activity or a message that `given` does not name stays as in the options.
- If an operation uses default results, `given` can select from them.
- A case can remove each use of an operation, for example with `"updates": {"add": []}`. The rules of the case
  can still name the operations of the world.
- The converter refuses a case that adds an alternative.
- The tool groups rules with identical cases. It saves each case in a directory with the name
  of its first rule. The tool saves the case for the standard checks separately in `standard-checks`.
  `twa` without `check` makes only the model of the options, without the rules that have `given`
  and without the standard checks of a case.
