# Check a real history

`twa conform` checks that a recorded run of a workflow is a run of the model of its world:

```bash
temporal workflow show --workflow-id transfer-1 --output json > history.json
```

```bash
twa conform tests/php 'App\MoneyTransferWorkflow' target/transfer options.json history.json
```

`history.json` is the output of `temporal workflow show --output json`. `options.json` is the world. The tool converts the
workflow with the options and groups the history events by workflow task. `everystate conform` checks the input batches.
The tool compares the recorded commands with the model commands for each completed task with matching inputs.
It reports an earlier command difference before a later input difference.
It prints one JSON object.

```json
{"conforms": true, "tasks": 3}
```

```json
{"conforms": false, "task": 4, "events": [19], "message": "The operation bookFlight fails with \"Full: No seats\\n\\nnonRetryable=true\", and the world does not list this failure"}
```

```json
{"conforms": false, "task": 1, "events": [5], "message": "The workflow task 1 of the history sends other commands than the code", "history": ["ExecuteActivity wrong"], "code": [{"command": "ExecuteActivity withdraw", "at": ["workflows/MoneyTransferWorkflow.php:29"]}]}
```

For a command difference, `events` lists the history event IDs of the compared commands in that task.
`history` lists the commands of the history in order. `code` lists the commands of the code in order, each as an object.
`command` is the command. `at` lists the PHP lines that can send it, when the converter knows them. The comparison ignores `at`.
The lists must have the same length.

- Compare activity starts, timer starts, child workflow starts, external signals, external cancellation requests,
  activity cancellation requests, timer cancellations, workflow completion, failure, cancellation and continue-as-new.
- Compare the command kind. For activity and child workflow types, compare the text after the last dot.
  Keep the entire name if it ends in a dot. Compare the full signal name and the ID of the child that receives the signal.
- Compare an explicit child workflow ID with the ID in the child initiation event.
- Compare the activity ID with the explicit ID or the ID that the SDK generates from the command sequence.
- Match an activity cancellation to the scheduled event ID and a timer cancellation to the timer ID.
- Compare markers by name and search attribute updates by command kind. Skip `Version` and `MutableSideEffect` markers.
  Skip a search attribute update with `TemporalChangeVersion` immediately after a `Version` marker.
- From the task that records SDK flag 3, compare update acceptance and completion by position and update ID.
- Ignore command arguments, other options and timer durations.

- `tasks` is the number of workflow tasks. `task` is the number of the first workflow task that the model does not allow,
  and `events` are the IDs of its history events.
- A mismatch can come from an input outside the world, a change to the workflow code or a model error.
  The tool gives these messages for known causes:
  - `The run starts with the arguments [...], and the world does not list them.`
  - `The operation <name> fails with "<message>", and the world does not list this failure.`
  - `The operation <name> fails with <class>, and the world does not list this failure.`, for a failure that is not an `ApplicationFailure`
  - `The operation <name> returns <value>, and the world does not list this result.`, when the world sets `results` of the operation
  - `The signal <name> with the arguments [...] is not in the world.`, and the same for an update
  - `The run gets a cancellation request, and the world is not cancellable.`
  - `The number of signals and updates is <n>, and maxMessages is <m>.`
  - `The workflow task has <n> events, and batchSize is <m>.`
  - `The number of lost attempts is <n>, and lostAttempts is <m>.`
  - `The history event <id> <type> refers to an operation that the workflow did not start.`
  - `The workflow task <n> of the history sends other commands than the code.`
  - `The model does not allow the workflow task <n> with: <events>.`
- The exit code is 0 if the history conforms, 1 for a mismatch, 2 for an error and 3 when the time limit or the memory
  limit stops the check. For code 3 the output gives the verdict `undetermined` and a message that names the limit.
  The code is also 3 when the history needs more rounds than the [bound of a loop on unknown data](model.md#unknown-conditions).
  Without the option `seconds`, the time limit is 60 seconds.
- If the tool finds a mismatch while reading the history, it stops before it saves the model.
- The output directory gets the model, `Replay<workflow>.tla`, `trace.jsonl` and `conform.cfg`.
  Run `everystate conform -trace trace.jsonl -config conform.cfg Replay<workflow>.tla` in this directory to repeat the input check.
  Run `twa conform` to check the commands too.

When a condition reads data that the model does not know, the tool tries both answers. The history conforms when one
sequence of answers gives its commands. A mismatch shows the sequence that matches the most workflow tasks. The result of an
operation whose value the model does not know can be any value, also a `float`.

If the options omit `arguments`, the model uses the input of `WorkflowExecutionStarted`.
If the options specify `arguments`, the input must match one of the listed tuples.

Before each task, the model loads the `Version` markers that the task recorded.
For each change ID, `Workflow::getVersion` returns `Workflow::DEFAULT_VERSION` (-1) until the task that recorded
the version. From that task, the call returns the recorded version. If the value is outside the supported range,
the tool reports a mismatch in the task that made the call, even if the task sent no commands.
The model uses side effect results in ID order. These markers do not change the IDs of later activity replies.
Replay runs accepted updates without calling their validators again.

The tool changes the history events into the events of the model:

| History event | Event of the model |
|---|---|
| `WorkflowExecutionStarted` | `start`, with the name of the argument tuple that has the values of the input |
| `WorkflowExecutionSignaled` | `signal` |
| `WorkflowExecutionUpdateAccepted` | `update`, in the workflow task that accepted it |
| `WorkflowExecutionCancelRequested` | `cancel` |
| `ActivityTaskCompleted`, `ChildWorkflowExecutionCompleted` | a reply with the result |
| `ActivityTaskFailed`, `ActivityTaskTimedOut`, `ChildWorkflowExecutionFailed` | a reply with the failure |
| `ActivityTaskCanceled` | a reply with an `ActivityFailure` whose cause is a `CanceledFailure` |
| `TimerFired` | a reply with `[]` |
| `ChildWorkflowExecutionStarted`, `ExternalWorkflowExecutionSignaled` | a reply with `null` |
| `StartChildWorkflowExecutionFailed` | two replies with the failure `child workflow execution already started`, for the result and for the start |
| `SignalExternalWorkflowExecutionFailed` | a reply with the failure `unknown external workflow execution` |
| `ActivityTaskStarted` with the `attempt` N | N - 1 lost attempts before the workflow task |
| `ActivityTaskTimedOut` with the retry state `MAXIMUM_ATTEMPTS_REACHED` | one more lost attempt before the workflow task |
| `WorkflowExecutionCompleted`, `WorkflowExecutionContinuedAsNew` | the command that ends the run, without its result or arguments |
| `WorkflowExecutionFailed`, `WorkflowExecutionCanceled`, `WorkflowExecutionTimedOut`, `WorkflowExecutionTerminated` | no check of the end kind |

- At each `WorkflowTaskStarted`, the tool groups the inputs since the previous task start into one batch.
  An update joins the task that accepts it, even though the acceptance event follows the task start.
  The batch gets the order of the RoadRunner plugin: signals and cancellation, then results, then updates.
- The tool matches replies and lost attempts by the order of dispatched operations.
  An activity or timer cancelled before dispatch takes no position. A child workflow takes two positions for its result and start.
- A side effect must have an ID and a result. The first call uses ID 1. Each call uses the next ID.
  Markers in the same workflow task can appear in any order.
- A version marker needs a change ID and an integer version. Search attribute updates need indexed fields.
  The reader accepts Go SDK language flags 1 through 9.
- The tool decodes the payloads with the encodings `json/plain` and `binary/null`.
- A failure gets the class from its info, the message from `message` and the previous failure from `cause`. The tool
  compares only what the workflow code asks for, see [Failures of operations](model.md#failures-of-operations). A
  `cause` that the code does not read does not change the verdict.
- The result of an activity that comes after `ActivityTaskCancelRequested` goes to the workflow only when the call waits for
  the cancellation (`WAIT_CANCELLATION_COMPLETED`). The tool reads this from the state of the model after the workflow task
  that cancelled the activity.

Limits:

- The tool compares each generated child ID with the original execution run ID and the child number. It skips timer IDs at start.
- If the history has no result for a side effect, the model uses the callback value. A missing marker fails the command check.
- The history reader does not read the result of a local activity from its `LocalActivity` marker.
- The tool stops with the error `The history event <id> <type> is not supported.` for other events such as a Nexus operation, `WorkflowTaskFailed`,
  `WorkflowTaskTimedOut`, and a child workflow that is cancelled, is terminated or times out.
- The tool checks child signal namespaces for a constant namespace set directly on the child stub options.
  It cannot distinguish different namespaces for the same child type or resolve dynamic options.
- The tool checks the start event reference of a fired timer. It does not verify the timer ID on that event.
- The tool does not check the control token of an external signal. Go rejects unknown timer IDs and signal control tokens.
- A rejected update has no history event. The tool numbers only the accepted updates.
- A retry after a failure also shows as a lost attempt.
- The converter checks rule references. The history check skips invariants, properties and rules.
- The tool ignores the end of the run after termination or timeout.
