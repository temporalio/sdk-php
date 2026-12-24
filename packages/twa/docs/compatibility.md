# Compatibility of two versions

To compare a new class with the version in production, save a snapshot when you build the production release.

```bash
twa snapshot tests/php 'App\Compatible\Sequential' production.json options.json
twa compatible --snapshot production.json tests/php 'App\Compatible\Reordered' target/replay
```

Use `twa snapshot <project> <workflow class> <file> [<options.json>]`.
The command prints `The tool wrote the snapshot of <class> with <n> commands to <file>.` on the standard output.
Keep the JSON file with the release. It contains the class name, the world options, the start arguments,
the results and the compiled model. It also contains the format number and a hash of both runtime modules.

Use `twa compatible --snapshot <file> <project> <class> <output>` in the new project.
The command uses the world in the file. It needs no old source files or Git history.
Use only snapshots from a trusted source. The checker loads the TLA+ code in the file.
If the format or runtime modules change, make a new snapshot from the old release with the new tool.

Compare the class at a Git ref with the same class in the working tree. Include edits that you have not committed.

```bash
twa compatible --against HEAD tests/php 'App\Compatible\Sequential' target/replay
```

Use `twa compatible --against <git ref> <project> <class> <output> [<options.json>]`.
The project can be a subdirectory of the repository. The command uses Git and tar to extract the old project
into a temporary directory. Both versions use the current project's `vendor` directory.
The command removes the temporary directory after the check. It leaves the working tree and index unchanged.

To compare two classes in one Composer project, give the old class a different name or namespace.

```bash
twa compatible tests/php 'App\Compatible\Sequential' 'App\Compatible\Reordered' target/replay
```

Use `twa compatible <project> <old class> <new class> <output> [<options.json>]`.
The options describe the world of the old version. The command uses the model engine. It ignores rules,
invariants and properties. Each result applies only to the events and bounds of this world.

Both versions use the start arguments of the old version. This includes default inputs.
The old model selects each batch. The checker matches replies and lost attempts by the order of the
operations that the workflow sent. A request that the workflow cancels before dispatch has no position.
A cancellation command includes the position, kind and name of its target.
A signal to a child includes the position of the child start. The output uses `#1` for the first operation.
The checker compares explicit child workflow IDs. Use a constant string for `withWorkflowId`.
If you omit the ID, the PHP SDK uses the parent run ID and a child counter. The checker compares the generated numbers. A start in a cancelled scope takes a number even if it sends no command.

The new version uses the recorded side effect values of the old version in order.
A recorded value can have a different type from the result of the new callback. The command refuses a new version that needs
the type of this value, for example for `++` or for a typed property. This also applies to a class that did not change.
If a value is missing, the new version uses its own callback.
Both versions process the same batch. The checker compares the commands in order in each workflow task.
It compares the command kind and the text after the last dot in each activity and child workflow type. For example, `Greeting.greet` matches `Hello.greet`.
If the type ends in a dot, the checker uses the full name. It always uses the full signal name.
For a Nexus operation, the checker compares the service and the name of the operation, not the endpoint and the arguments. It ignores the cancel of an operation with the cancellation type `Abandon`, because the RoadRunner plugin sends no command for it.

The output shows full names. The checker compares explicit activity IDs. Use a constant string for `withActivityId`.
The checker ignores acknowledgements, arguments and other options.
Two positive timer durations match. The Go SDK records no `TimerStarted` event for a zero or negative duration.
A negative duration returns an error. The checker compares the commands that follow the error.
The same rules apply to `awaitWithTimeout`.
The checker compares commands in the last task too. If the old run completed, the new run must complete.
If the old run continued as new, the new run must continue as new. Other end kinds impose no such condition.
A new run that ends sends no more commands. If the old run sends a command after that task, the versions are not compatible.
A PHP `\Error` in the old version stops the workflow task. The server keeps no command of this task, and it gives the same
events, signals and updates again until a worker completes the task. Thus the checker compares nothing in this task and after
it, and a repair of the error is compatible. All tasks before it must match. The result does not tell that the new version
has no PHP error in this task.
A new version that stops with a PHP `\Error` in a task that the old version completed is not compatible. The message names
the error, for example `The new version stops with the PHP error DivisionByZeroError in the workflow task 2: Division by zero.`
The checker ignores the result and the arguments of the next run.
When the options permit a failure of an operation, the old run gets each kind of the failure that the old or the new code asks for. A snapshot holds each kind, because the new code is not known.
For example, the Go replayer rejects a closed history if the new code adds an activity after the last activity.
The checker compares all tasks with one invariant. If the first difference closes the old run,
the checker searches again for a difference in an open run. It reports an open difference first.
If it finds only a difference in the closing task, it says whether it finished the search for open runs.
With `maxOperations`, it checks whether the bound stopped a run before it reports that the search finished.
The Go SDK skips the command comparison for query tasks and partial histories.
A new signal cannot select a branch if the old world has no such signal.

Use `Workflow::getVersion` to keep the old order of commands during replay. The new model uses the version
that the old model recorded for the change ID by the end of the current task. If the old model has no version
for the ID, the call returns `Workflow::DEFAULT_VERSION` (`-1`). Keep the old path for that value.
If the value is outside the new bounds, the check reports an incompatible change.
The comparison ignores version markers and their search attribute updates.

- Exit code 0 means that the versions match. The output gives the number of distinct product states,
  for example `{"compatible":true,"states":3}`.
  Two [choices](model.md#unknown-conditions) of one workflow task with the same condition text have the same answer in both
  versions when the condition reads the same data. The data are the values of the constants, the assignments to the
  variables and the properties, the conditions around these assignments, and the methods that the condition calls. If one
  of them is different, each version takes its own answer. A condition that reads a static variable, or a static property
  that the code changes, also takes its own answer in each version, because a new worker process starts with the first
  value. The line of the condition has no effect. If the comparison uses this rule, the output names it in `assumptions`.
- Exit code 1 means that the commands differ, the new code stops with a PHP error, or the new code does not support a version. The output gives the tasks up to the first difference.
- Exit code 2 means that the converter or the checker stopped with an error.
- Exit code 3 also means that the versions send the same commands only for some answers of a
  [choice](model.md#unknown-conditions). The message names each choice.
- Exit code 3 means that the operation bound, the [bound of a loop on unknown data](model.md#unknown-conditions), the time limit or the memory limit stopped the search before it found a difference.
  The output gives the verdict `undetermined` and a message that names the limit. Without the option `seconds`, the time
  limit is 60 seconds. `compatible --snapshot` takes `seconds` from the options of the snapshot.

The comparison of `Sequential` and `Reordered` gives this result. Each command has `at` with the list of PHP lines that
can send it. A list with more than one line means that the command can come from each of these lines:

```json
{
    "compatible": false,
    "tasks": [
        {
            "batch": [{"event": "start"}],
            "earlier": [{"command": "ExecuteActivity alpha", "at": ["workflows/Compatible/Sequential.php:18"]}],
            "later": [{"command": "ExecuteActivity beta", "at": ["workflows/Compatible/Reordered.php:18"]}]
        }
    ],
    "message": "The new version sends other commands in the workflow task 1"
}
```

The output directory contains `Earlier.tla`, `Later.tla`, the shared runtime, `Product.tla` and `Product.cfg`.
Run `everystate -json Product.tla` in this directory to repeat the check.
