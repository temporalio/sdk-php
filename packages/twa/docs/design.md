# Design: world, case, rule

This document gives the decisions behind the rule checks of `twa`.

## Terms

- **World.** All that can occur in one workflow: the workflow code, the possible argument tuples, the
  possible results and failures of each activity and child workflow, the possible signals and updates,
  the cancellation request, and the bounds. One workflow has one world. The world is the model.
- **Case.** A part of the world. A case removes alternatives from the world. It never adds one.
- **Rule.** A statement that must hold in each run of the world or of a case.
- **Check.** One run of the model checker for one rule.

## Decisions

1. **One world for each workflow.** The world is written one time. It is the only source of the
   arguments, failures, results and messages. A test does not write a second model.
2. **The model contains all alternatives.** One model with two failures contains the runs with no
   failure, with each failure, and with the two failures. One model with three argument tuples chooses
   one tuple at the start. The cost of the tuples is a sum, not a product.
3. **A case narrows the world.** A case keeps a subset of the argument tuples, of the failures, of the
   results, of the signals and of the updates. It can switch off the cancellation and make a bound
   smaller. The tool makes the model of the case from the world. Thus the check of a case is exact for
   each kind of rule. The tool refuses a case that adds an alternative.
4. **A condition on the run is not a case.** "The deposit failed" is a condition on a state. A rule
   gives it as `when`. A case tells only what cannot occur.
5. **A rule must apply.** A `when` rule and a `leadsTo` rule also check that their condition holds in
   some run. If it does not, the check fails. A rule that never applies does not pass.
6. **A bound is honest.** `maxOperations` stops an open run after a number of operations. An `eventually`
   or `leadsTo` rule in a bounded model means: no run breaks the rule before the bound, and some run
   gets to the goal before the bound. A run that ended is never excused. When the bound stops a run, a check
   without a violation is `undetermined`, see decision 39. A raw temporal property
   together with `maxOperations` is refused.
7. **The tool checks the names.** An unknown activity, property, status, tuple name or message stops
   the check with an error.
8. **Ghost state on demand.** A rule can count the received signals and updates of each name and argument
   list, and the updates of each outcome. The model keeps a count only for each name and argument list that
   a rule of the model reads with `received`. It keeps the updates with their message, outcome and result
   only when a rule of the model reads an update expression. A model without such a rule has the same module
   text and the same states as before. Thus a rule pays for the history that it reads, and no other model pays.
9. **Verdicts.** Each check gives one of five verdicts, or `error` (decision 34): `holds`, `violated` (a run breaks the rule),
   `vacuous` (the condition of the rule never holds), `undetermined` (the bound hides the answer) and
   `possible` (the answer depends on a choice, see decision 47). A
   failed check is not always an error in the workflow. The verdict tells the reason. When the check
   `<rule>Applies` or `<rule>Reaches` fails in a bounded model, the tool checks on the same model if
   the bound stops a run. If no state is stopped, the search was complete and the verdict is `vacuous`.
   Else the answer can be after the bound and the verdict is `undetermined`.
10. **Standard checks.** `"standard": true` adds checks that each workflow must pass: some run finishes,
    each run finishes, no run ends with an open operation other than a timer, with a PHP error or with a running handler, and
    some run starts each activity and child workflow. They give normal outcomes
    with fixed names. Without `standard` the output does not change. `"standard": {"given": {...}}` runs
    the standard checks on the model of a case. The tool narrows the world and refuses the case as for a rule.
11. **The environment owes replies, not messages.** The server always replies to an activity, a child
    workflow and a timer, and it always starts the run. Thus the fairness applies only to a batch with a
    start event or a reply. A signal, an update and a cancellation can arrive, but they do not have to arrive.
    A lost attempt can occur, but it does not have to occur. Reason: a case that removes a message must
    be a narrowing also for liveness. Each run of a case is then a run of the world, and a case never changes
    `holds` of an `eventually` rule to `violated`. A run that waits for a message that does not come is a run
    of the world: `eventually` on it is violated with the trace of the wait. Write the rule from the message,
    for example `leadsTo` from `received` of the message. One reply cannot wait for ever behind other replies:
    each model that the checker can finish has no cycle of real steps. Each step makes a counter larger, and
    `maxOperations` stops an endless workflow. Thus a fair run ends in a state with no owed reply.
    `StandardFinishes` keeps an explicit assumption: when each signal and update that the world allows
    arrives, each run finishes. Its formula has the fairness of each delivery without a cancellation as its
    premise. A cancellation and a lost attempt stay optional. `maxMessages` is a bound: when a run stays open
    after it got `maxMessages` messages in a world with signals or updates, `StandardFinishes` without a violation and
    `StandardCanFinish` without a finished run are `undetermined`. A larger bound can change both answers.
    The default bound of one message hides a message that the world allows, and the assumption is about each message.
    Thus, when the user gives no bound, `StandardFinishes` gets a second search. It permits as many messages as the
    world has different messages, also equal ones, and after this number each message that did not arrive. The search
    has no exception for an open run, so only `holds` is an answer. An open run keeps `undetermined`, because one more
    equal message can end it.
    A run that `maxOperations` stops has no more batch, thus it stays in
    its state.
12. **The retry limit belongs to the call.** The limit of lost attempts comes from the options of the stub
    that starts the activity. Two stubs of one activity type keep their own limits. The last attempt can also
    be lost. Then the activity ran, and the workflow gets a timeout. A limit that the tool does not
    know can be 1, thus each lost attempt of such a call is a choice (decision 47).
13. **The tool never executes PHP.** The model is the only engine of the tool. The real SDK is an oracle of the tests
    only, see decision 26.

## Options

```json
{
    "arguments": { "small": ["A", "B", "ref", 10], "large": ["A", "B", "ref", 1000000] },
    "failures": { "withdraw": ["no funds"], "deposit": ["closed"] },
    "signals": { "cancel": [[]] },
    "rules": {
        "DepositFollowsTheWithdrawal": { "never": { "and": [{ "started": "deposit" }, { "not": { "completed": "withdraw" } }] } },
        "FailedDepositKeepsTheMoney": {
            "given": { "arguments": ["small"], "failures": { "withdraw": [] } },
            "when": { "condition": { "status": "failed" }, "then": { "equals": [{ "executed": "withdraw" }, { "value": 1 }] } }
        }
    }
}
```

`given` is the case of a rule. Each key of `given` replaces the same key of the world with a subset:

| Key | Subset of |
|---|---|
| `arguments` | the names of the argument tuples |
| `results`, `failures` | the values of each named activity or child workflow. An activity that is not named stays as in the world. A case that removes each result and keeps no failure is refused |
| `signals`, `updates` | the argument lists of each named message. A message that is not named stays as in the world |
| `cancellable` | `false` switches off the cancellation |
| `maxMessages`, `batchSize`, `lostAttempts`, `maxOperations` | a value that is not larger than the value of the world |

## Check of the rules

1. Read the world and the rules.
2. For each different `given`, make the options of the case and convert the workflow. Two values of
   `given` that make equal options share one model. The model of a case has no `invariants` and no
   `properties` of the world.
3. For each rule, run the checks of the rule on the model of its case.
4. Give the outcome of each check with the trace of a violated rule. The first step of the trace shows
   the chosen argument tuple.

## Open decisions

- **Unknown values.** `{"any": true}` fits a value that the model does not know. A comparison on such a value stops the
  model with an error, because a verdict would be a guess.

## Recorded runs

`twa conform` asks one question: is a recorded run of the workflow a run of the model of its world? The answer
shows when the world is too narrow or when the model is wrong.

- **The check uses the model checker.** `everystate conform` matches one observation for each workflow task with the
  action `Next`. The specification does not change. The observation is the batch of the task. A lost attempt is one more
  `Next` step with the batch of the `Lose` action.
- **The end follows the Go replayer.** Completion and continuation require the same end kind. Other end kinds impose no condition.
- **The world explains the answer.** When the run does not conform, the tool compares the first task that does not match
  with the world and names what the world does not list. Otherwise it gives the text of the model checker.
- **The model decides the cancellation type.** The history does not tell if an activity call waits for its cancellation.
  The tool reads `wait` of the operation from the matched state after the task that cancelled it.

## Decisions of the second stage

### 14. Differential testing is the test of the converter
The oracle of the tests is the real SDK. A small workflow that converts must give the same verdict in the model and in the oracle. Each defect of the converter gets a fixture that both check. A place where the model cannot be exact refuses the conversion. It does not give a value.

### 15. The current scope owns a request
The SDK gives a request to the current context, not to the scope where the code is written. `Workflow::async()` leaves the context of the child current until the caller resumes. The runtime keeps the field `current`. The flag `FeatureFlags::$restoreCallerScopeContext` of the SDK changes this behaviour. The model follows the default (flag off). Worker flags as a world option are open work.

### 16. A rule reads only what it can show
`result` is the value of a completed run. An object is its properties in declaration order. Values of different types are not equal. A path segment is a PHP array key. A comparison with a value that the model does not know stops with an error that names the rule.

### 17. Compatibility of two versions is a product of two models
The earlier model takes the batches. The later model gets the same batches. The command streams must be equal by kind and name in every task, including the last one. The new run must match an old completion or continuation. The checker ignores other end kinds. One invariant checks all tasks. If the first difference closes the old run, a second invariant checks only open tasks. An open difference takes priority. The checker tests the operation bound only when it needs to confirm that the search finished. It ignores arguments, other options and timer durations. This is the relation of the Go SDK matcher that RoadRunner uses. `getVersion`: a new run takes `maxSupported`. The later model of the product takes the version that the earlier model keeps for the change id, else -1. A version outside the supported range is an incompatibility. The earlier version comes from a second class, or from a git ref.

### 18. The binary is the runner
The binary is the only runner of rule files. `twa test` reads rule files with the Mago parser and does not start PHP. `twa audit` checks each workflow class of a project in one process. The tool never executes user code.

### 19. Budgets give a verdict, not an error
The option `seconds` limits the processor time of all checker runs of one check. The option `memory` limits one checker run. A run that passes a limit gives `undetermined` with the cause. `audit` keeps the whole tool under 1 GB by default. `audit` starts with `maxOperations` 8. For a class that this bound cuts, see decision 37.

### 20. One search for many checks
Holding invariants of one world share one checker run with all cores. The standard check "each operation starts" uses a cover search: ask for a state that starts half of the operations without a witness, remove each operation that the trace starts, repeat. A fixed cost per operation is a defect.

### 21. The default world comes from types
With `"alternatives": "types"`, the model uses the declared result type when the world omits `results`.
It generates both boolean values for `bool`, the declared value for `true` or `false`, 0 and 1 for `int`, and each case for an enum.
For `array` and `iterable` it generates only an empty array. For `string` it uses the operation name when the code compares the result directly with a constant. Else the text is unknown data, because no code path may depend on a text that the tool invented (measured: a comparison in a private method gave `holds` for six checks of a workflow that throws). The same rule applies to the texts in the objects and arrays of a result. A start argument and an argument of a message keep their invented text: an unknown text makes more states also when no branch reads it (measured: `SignalWorkflow` of samples-php went from 0.1 s to 7.3 s and lost four right `holds`).
For `void` and `null` it uses `null`. A nullable type adds `null`. If the type gives no value, the user must supply `results`.
Constants that the code compares an input with are the second source (19 % of 616 real conditions; null and truth tests are 29 %). An integer or a string constant joins the alternatives of the input when the code compares the input directly with it: `==`, `===`, `!=`, `!==`, `<`, `<=`, `>`, `>=`, a `match` arm, a `case` of `switch`, or `in_array` with a literal list. An order comparison also adds the neighbour value on the other side of the constant. The inputs are the start arguments, the arguments of signals and updates, and the results of activities and child workflows. Only the input itself, or a plain variable that holds it directly, counts. The tool does no data flow analysis. Each start constant gives one more start tuple beside the tuple of the default values. The tuples stay inside the model: each report shows the values of the start arguments.
Independent deciding values multiply. "One value at a time" keeps the verdicts when the values are independent, and misses each defect that needs two values (measured: 6 of 6 missed; pairs find 5 of 6). The audit world changes one parameter of a message at a time: the number of messages is the sum of the alternatives of the parameters, not their product. A report with such a message has a hint that names the options `signals` and `updates` of `check`, which give all combinations. A static check that proves that two deciding values never meet in one condition, one data flow or one wait is open work.

### 22. Mago
The parser crates are linked into the binary. A Mago extension host (external worker protocol, since Mago 1.47) is a later way to show the determinism findings in `mago lint`. It is not the way to build the model: the model needs the whole class and its callees in memory.

### 23. The state keeps only what can be observed
Two runs that took different alternatives of a result must become one state when nothing can tell them apart. A local variable after its last use, a settled promise that nothing holds, a closed scope, and the arguments and result of a completed operation that no check of the run reads are not part of the state. Then independent branches add states and do not multiply them. This is the sound form of "one value at a time": the checker merges, and no proof of independence is necessary.
The Mago analyzer is not linked. A probe on 23 refused expressions of the open-source corpus showed that it lifts 6 of 69 refusals, adds 20 crates and makes the binary six times larger, and it does not know the result of a Temporal call. Each fact that lifted a refusal was docblock metadata (`@var`, `@return`, `@mixin`, `@template`). The type resolution of the tool reads these docblocks itself.

### 24. A sampled search after a budget stop
A full search that a budget stops proves nothing. Then the tool samples runs with a fixed seed and a growing depth inside the same budget. A violation that a sampled run shows is a true answer and has a trace. No finding stays `undetermined`, and the message gives the number of sampled runs and the depth. A temporal property is not sampled.

### 25. A history is a replay, and the Go matcher is the rule
`conform` runs the code as a replay. The start arguments, the version of each change id and the value of each side effect come from the history. A command of the code matches an event of the history by the relation of the Go SDK function `isCommandMatchEvent`, because RoadRunner uses that function. The tool compares what that function compares: the kind, the last part of the type name, the target of a cancel and of a signal, the name of a marker, the update id. Equal command orders give equal generated activity and timer IDs. The tool compares explicit activity and child workflow IDs. Only compatibility and history checks count generated child IDs. The SDK takes a number before it sends the request, even if the scope rejects it. Go looks up the recorded child ID when it handles the initiation event. The tool ignores arguments, other options and durations. A timer of zero duration sends no command.

### 26. The oracle runs the unchanged SDK
The oracle of the tests gives each sequence of event batches to the real SDK worker without a server. It enumerates the batches with the rule of the model, so its runs are the runs of the model. Its worker script must not replace, extend or patch a class of the SDK. A difference is corrected in the model, or in the host that plays the server, never in the SDK that the worker loads.

### 27. Time is an order, not a number
Known durations order the open timers of one run. The server sorts them by the start time plus the duration, then by the event ID. The model has no clock: a timer keeps its duration and the longer timers of its own workflow task. The start times of two timers of one task can differ, thus a shorter timer overtakes only with a margin of one second. A timer that starts in a later task has an unknown start time, thus it never overtakes. Each order that the rule gives is an order of the due times, thus the rule has no cycle and one timer can always fire. `compatible` and `conform` do not use this order. They compare histories and ignore durations, and an open run can have timers of an earlier version. A rule with durations gives a false `compatible: true` there.

The time of a workflow task is equal for the whole task and strictly larger in each later task. The size of the step is not known. Two values of `Workflow::now()` can be compared for order. The identity of a time value is its task together with its frame, because the SDK makes a new object for each frame. Arithmetic on time and the formatted text of time are values that the model does not know.

### 28. An unknown value stops a rule
A rule that compares a value that the model does not know gives an error for each rule kind. It never gives `violated` or `holds`. An answer that comes from an unknown value is a wrong answer.

### 29. Each formula of the options is a check
A raw formula in `invariants` or `properties` is a check with a verdict and a trace, and it goes through the same scheduling as a rule. An option that the tool reads and does not examine is a silent wrong answer.

### 30. Memory has a default limit
Without the option `memory`, the sum of the checker processes that run at one time stays below 1024 MB. A run that stops at the limit gives the verdict `undetermined`.

### 31. A stub is known by its type
A value whose declared type is `ActivityProxy<X>` or `ChildWorkflowProxy<X>` is a stub of `X`, also when a foreign builder made it. The type resolution reads `@method`, `@method static`, `@return` with generics, `@mixin` and `@template`. A call that only a docblock declares has no effect in the model except its return type. From a foreign builder, the tool reads a cancellation type that is an argument of the static builder method, and the option setters in a builder method with one `return` statement. It does not read the other options.

### 32. The memory budget is for the whole tool
The option `memory` is the budget of the tool process and all its checker processes together. The tool keeps a constant 64 MB for itself, because its resident memory changes from run to run and a verdict must not depend on it. An audit of 45 classes needs 52 MB. The checker gets the budget minus these 64 MB, minus a reserve of 128 MB for the part of the checker that `-Xmx` does not count. Decision 41 makes the tool watch the memory of each checker. `audit` divides the budget minus the tool by the number of parallel checks, and each check keeps its own reserve. `audit` and `test` start only as many parallel checks as get 256 MB of the budget minus the tool each. One function computes this number for both commands. Without this limit, 8 threads under the default budget give each checker less than the reserve, and no check of a large project starts. When the result is less than 2 MB, the check is `undetermined` with the memory message and no checker starts. A checker report keeps the whole trace only when the outcome shows it: the violation of an invariant or a property, and a sampled run that `conform` replays. Each other report keeps only its last state, because a trace of 300 states is 35 MB of JSON.

### 33. The audit world holds each declared input
A class alone does not tell which signals, updates and failures its clients send. A world without them makes a workflow that waits for its own signal fail `StandardCanFinish` and `StandardFinishes`, and a compensation that only a failure starts fail `StandardStarts_`. Thus `audit` puts each signal and update method of the class into the world, with the type alternatives of its parameters one parameter at a time (decision 21), and sets `maxMessages` to the number of these methods. Each activity and each child workflow gets one failure beside its type alternatives, in the form of the option `failures`. `audit` compiles the class one time to find these names, then checks the world. Cancellation stays off in this world, because a cancellation request in each world makes each class more expensive and only some classes handle it. A class that can catch a cancellation or starts a scope gets a second world with a cancellation request, for the two checks of the cancellation and for each `StandardStarts_` check that the first world does not answer, and only when no limit stopped the first world. The operations that a cancellation starts are not a defect, thus the tool asks the second world and does not tell the user to run something else. The second question has the failures, because a cleanup can start an operation only after a failure of the operation before it. A workflow that only a cancellation ends has no defect either. The proof needs three answers: each run ends after the cancellation, no run ends without a cancellation and a failure, and no run stops. The third search keeps the failures, because a failure can lead to a wait that nothing ends, and the trace of the violation shows only the shortest run. It looks one message ahead in each state with no open operation: a suspended workflow wakes on `resume`, a dead wait does not wake. `maxMessages` limits only the total number of messages, so a run can also get the same signal two times. A limit for each name needs a new field in the state of each model. The number of methods is a guess of the tool: a workflow that waits for five updates has one update method. Thus a violated `StandardCanFinish` of a class with a message is not a proof. `audit` doubles `maxMessages` up to 8 for this check only, and a class that still does not finish is `undetermined`. `StandardFinishes` needs no larger budget, because a run that stays open after `maxMessages` messages makes it `undetermined`. A method that the world leaves out, because an argument has no value, makes both checks `undetermined` when they find no finish.

### 34. One rule for the exit codes
Each command uses the same four codes. Code 0: each answer is good. Code 1: a check is violated or vacuous, a finding exists, two versions differ or a history does not conform. Code 2: no answer, because of the command line, the options, the project or the converter. Code 3: a bound, the time limit or the memory limit stopped a search, or a check is `possible`, and no check is violated. Code 1 takes priority over code 2, and code 2 takes priority over code 3. A vacuous check is a failed check in each command: a rule whose condition never holds shows nothing about the workflow, so its outcome has `passed: false`, and its message names the condition and the options of the world that can make it hold. A stopped search never gives code 0: `compatible` with a bound that stops a run gives `undetermined`, not `compatible`. An error that belongs to one check is the outcome of that check with the verdict `error`, and the other checks keep their outcomes. Thus the violation of one rule is not lost when another rule stops with an error.

### 35. A workflow task is limited by CPU time
The oracle stops a workflow task that does not end. The limit is 5 seconds of CPU time of the worker process. The host measures it in slices of 20 ms: with `proc_pid_rusage` on macOS and with `/proc/<pid>/stat` on Linux. The PHP function `set_time_limit` is not used, because it counts wall time on Apple Silicon and on Linux with thread safety. A wall limit made a correct workflow fail on a machine with a high load. A wall bound of 300 seconds stays as a backstop for a process that does not use the CPU.

### 36. A version read sends no command
`Workflow::getVersion()` settles in the same step and the scope takes the value on the loop. The model sends no command for it, because the SDK sends none: a `GetVersion` command in a trace is a command that no real worker sends, and the model and the oracle must give the same trace. The version that the workflow reads is part of the state, and `compatible` reports a version of the old run that the new code does not support.

### 37. A cleaned state closes the loops of a workflow
The first round of the audit searches the plain model with `maxOperations` 8. A class that it decides pays nothing for this decision. For a class with an open check, the audit searches the cleaned model (`runtime/MergedRuntime.tla`) with no bound on the operations.

The search of the cleaned model runs one time for each world search, after the first round, and only for the checks that this round left open. It has at most a quarter of the time of a round. A certain answer ends the work on a check. A `possible` answer does not: the larger bounds of the plain model search the game of decision 59, which can make the violation certain. The cleaned model has no game.

The cleaned model changes the state after each workflow task, not the view of the state. It sets the dead variables of a waiting scope to `Null`, removes each scope, promise, object and operation that nothing can reach, and gives new numbers in the old order. The order stays, because the runtime compares and reads the numbers: a nexus operation and its start are neighbours, and two timers have an order. The names of the finished operations stay for one state, so that `StandardStarts_<name>` can see them. A clean of the view only is not sufficient: the numbers of the state still grow and each round of a loop is a new state.

- **A condition with a timeout.** When the timer wins, the cancellation hook of the condition stays in its scope, as in the SDK. Each round of a loop adds one. The clean keeps the first of adjacent hooks of this kind, because the others only repeat it.
- **Unknown branches.** An answer of `remembered` (decision 47) is state only while code can read it again. It is live in these cases, and the clean drops each other answer, as a dead variable:
  - The answer of a scope: a path from the point where the scope waits comes to a test of this answer before a write that removes it.
  - The answer of an await condition: the await is open.
  - The answer about properties of objects, which each scope can read: an await condition, a callback or a routine that can still start reads it before a write that removes it, or a waiting scope reads it as above.
  The field `guessed` stays, because it decides between `violated` and `possible`. The fields `cut` and `assumed` stay, because a verdict reads them.
- **Rounds of a loop.** The counter of a loop with an unknown condition is not data of the workflow, and it makes each round a new state. In the cleaned model it counts only the rounds in one workflow task: the clean sets it to 0 at the end of the task. Thus a loop that waits in each round closes and has no bound. A loop that does not wait still stops at the third round, and the verdict is `undetermined`.
- **A violation on a choice.** The rule of decision 47 stays: a violation that only runs with a choice show is `possible`. In the graph of the ends, a run without a choice is a path through states that are not `guessed`.
- **Facts about the past.** Two checks read a fact that no code reads again. `StandardCleanupRunsAfterCancel` asks whether a scope got a cancellation before the rejected command, so the clean keeps one such error. `StandardAwaitsAreYielded` reads the open conditions at the end, so the clean keeps the first condition that no code waits for.
- **After a cancellation request.** `StandardFinishesAfterCancel` reads a graph with the cancellation events. Each state after the request must reach the end through answers. A message is not a way out there, because the formula of the plain model does not promise one.
- **Tokens.** The clean renames the token of a nexus operation (`token-3`) only as a whole value. A workflow that reads a token can put it into a longer text, so such a workflow keeps the plain model and the growing bound.
- **The search must close.** `Closes` stops the search at 512 workflow tasks or 1000 states. This is a stop and not a cut: the verdict is then `undetermined`, never `holds`.
- **Ways out.** `StandardFinishes` has no fairness formula here. The tool reads the closed graph. A state is good when answers and messages can bring the run to its end. A state that is not good gives `undetermined` when the bound `maxMessages` stops the messages there. Each other state that is not good, also a wait that no message ends, gives `violated`, with the shortest trace and one round of the cycle. The message names the operations of the cycle and what ends it. An answer that is a failure does not count as a way out when the same operation can also succeed.
- **A loop with a way out is an assumption.** The checker cannot know that a poll returns `true` at some time. So the check holds, and the assumption names the operation and the value.
- **A counter keeps the state infinite.** `$page++` gives a new state in each round. The check stays `undetermined`, and the message names the variable. The audit still tries the larger bounds, because a run that stops for ever can need more operations than the bound 8.
- **Messages.** The search of the ends sets the number of delivered messages to 0 after each task without a running handler, so a run that needs one more message gets it. Data that grows with each message, for example a list of names, makes this graph infinite. The tool stops it at two times the states of the graph with `maxMessages`, plus 1000, or at 64 workflow tasks more than that graph has states, and then reads the graph with `maxMessages`. In the test projects, samples-php, features and 45 public projects, a closed graph needs at most 638 states above the two times, and a growing list needs 376 tasks for its 1500 states. In that graph, a run that can only wait for one more message gives `undetermined`.
- **Real traces.** The tool replays each trace on the plain model. Thus the numbers, the commands and the lines are those of the run.
- **An error stays at its check.** When the cleaned model stops with an error or has no time for a replay, the audit keeps the verdict of the plain model.
- **Only the audit uses it.** `check`, `test`, `conform`, `compatible`, `replay` and the run engine use the plain model.
- **The proof is a comparison.** The test `both_forms_give_the_same_verdicts_commands_and_final_states` runs both forms together and compares in each state the commands, the choices, the status, the open operations, the possible next events and the cleaned state of the full run. A class with an endless loop is compared to a depth of 8 workflow tasks. `comparison_of_both_forms_finds_each_seeded_error` puts 24 errors into the clean and requires that the comparison finds each one.

The clean costs CPU time in each state: CancellationScope of samples-php with two events in a workflow task goes from 31733 to 1722 states, but only from 12 s to 8 s. It pays for a loop and for a class that has too many states, and not for a small class. One part costs nothing and is always on for `check`, `test` and `audit`: the converter sets the dead variables of a scope to `Null` in the block that suspends it. Its gain is small: no finite class of samples-php loses a state, and the ClusterWorkflow test goes from 8727 to 7647 states.

### 38. A query reads the state and changes nothing
A query result is a value of the state after each workflow task, not an event. The oracle asks the worker after each workflow task, in a forked copy of the worker, with one `InvokeQuery` in its own batch, as the RoadRunner plugin sends it. Thus a query never changes the path. The model computes the query method from the state with no effect, because the SDK runs a query in a read-only scope that refuses commands. A query that sends a command, yields or writes a property is refused. A query has no result before the first workflow task and in a stuck run, because the SDK has no process before the start and the plugin fails the task of a panicked run. The model keeps a query result only when a rule uses it, and the result is a function of the state, thus it adds no distinct state.

### 39. A bound that stops a run gives no `holds`
A check that must hold and finds no violation gets `holds` only when the bound stops no run. Else a violation can come after the bound, and the verdict is `undetermined` with the bound and the advice to give a larger bound. A check that finds a state keeps `holds`, because a state before the bound is a real state. Whether the bound stops a run is a fact of the model, not of the check. Thus one search of `BeforeTheBound` serves all checks of one model. It runs only with `maxOperations` and only when a verdict needs it. `audit` doubles the bound for this `undetermined` as for each other one. A class whose runs never end stays `undetermined` with the last bound.

### 40. A sent signal is not an operation
The operation expressions see only activities and child workflows. A signal that the workflow sends is a command with an operation ID, but it has no result that a rule can use, and the model knows the names of the operations only from the activities and the child workflows. Thus a sent signal is seen only by `sentSignals`. `sentSignals` selects by the name, the arguments and the target: a child workflow by its type, or an external workflow by its workflow ID. The Go SDK identifies an external signal by the signal name and the workflow ID, thus a later model of the external stub uses the same rule form.

### 41. The cache key is the text that the checker reads
The result of a checker run is a function of the module texts that it reads, of its configuration, of its arguments and of the checker build. The key holds all of these: the module and each module that it extends or instantiates, the configuration, the arguments, and the output of `everystate -version`. The cache keeps the raw answer of the checker, and each build of the tool reads it again. Thus a change of a PHP file, of an option or of the tool changes a text, and the cache gives no stale verdict. A file dependency graph is not necessary, because the model text already contains each fact that the PHP files give. The worker count is not in the key: `everystate -help` says that the result is the same as with one worker, and 21 configurations of 5 models gave the same output bytes with 1, 2, 3 or 4 workers and with one worker for each core, also for violations, temporal properties and sampled runs. The limits are not in the key, because the answer of a finished search does not depend on them. A stopped search is kept beside the key with its limits, see decision 51. A run that ends with an evaluation error (exit code 75) or a failed `Assert` (exit code 76) is kept, because the model text decides it: the output is the same with each worker count. Exit code 255 is not kept, because the checker gives it for an out-of-memory stop and for other errors. Another process can replace the model files while the checker runs, so the tool proves the key after the run: it keeps the answer only when it still holds the lock of the output directory and the model text on disk gives the same key.

### 42. The tool does not contain the oracle
All the logic of the tool is in Rust. The binary has no PHP worker, and no command starts PHP. The oracle is in `tests/oracle`. The Cargo feature `oracle` adds it to the library, only the tests turn it on, and it is not a default feature. A refusal of the converter tells what the user can write in place of the construct, or it names only the construct and the line. A static tool must not execute the code of a project. The main use of the tool is code that may not even run on the machine: a project without its dependencies, a workflow that calls services, a project that the user does not trust.

### 43. Mago shows our findings, it does not run our analysis
Mago 1.68 runs an external linter as a worker process, and the worker can only answer. Mago sends one file per request: the source, a flat syntax tree and the resolved names. A lint worker cannot ask Mago for a different file or for a class, thus Mago gives no project view. Mago drops the result of the worker reducer at the end of the run, thus there is no end-of-run channel for a result of the whole project. Our check follows calls across the project and must know all workflow classes, and an `audit` verdict is a trace that takes seconds for each class, not a place in one file. Thus `mago-worker` opens the project once, runs `lint` on all workflow classes and answers each file from that result. `audit` stays a separate command. A `lint` on the tree of Mago would be a second analyser.

### 44. The oracle does not join states
The oracle walks the full tree of paths. A prototype joined two nodes that had the same key. The key was the host state plus a digest of the SDK object graph, and a token check proved that no local variable lives across a suspension. On Features Signal with a bound of 6 it walked 81 paths in place of 326, in 14 seconds in place of 72, with the same verdicts. It is not in the oracle, for three reasons. PHP cannot read the local variables of a suspended generator, so the proof is syntactic and does not cover `compact()`, `extract()`, `eval()` and `$$name`. A class that keeps a local variable across a `yield` gets no gain, and that is the usual PHP style: the CancellationScope sample stays at 24 paths. A key without the local variables gave a wrong `holds` on three fixtures. The `holds` of the oracle must need no argument. The speed of the oracle comes from the warm parent process, which does not change the search.

### 45. The tool watches the memory of each checker
The option `memory` promises the sum of the memory of the tool and all its checker processes. `-Xmx` cannot keep this promise alone. The measurement of `everystate` 0.4.13 gives three facts. `everystate conform` refuses `-Xmx` and has no memory option. During the search the resident memory passes `-Xmx` by up to 1/8 of the heap plus 16 MB. A sampled run writes a trace of up to 2048 states, and `-Xmx` does not count this memory: the run ends with 199 to 229 MB of physical footprint at `-Xmx64m`, `-Xmx400m` and `-Xmx873m` alike. Thus a smaller `-Xmx` does not make the trace smaller, and a reserve for it in `-Xmx` only takes heap from the search. Thus each start of the checker goes through one function. It keeps `-Xmx` of the share minus 128 MB as the first limit. At each poll it reads the memory of the checker: the physical footprint (`proc_pid_rusage`) on macOS and the resident memory (`/proc/<pid>/statm`) on Linux. When the checker passes the share, the function stops the checker, and the check gets the memory message. The tool uses no private interface of the operating system, so it builds and behaves the same on macOS and on Linux. A checker can grow faster than one poll of 5 ms, and then it passes the share for that time.
A sampled run writes its report to `sampled.json`, and the tool keeps only its last state. The replay reads only the batches from the file, and the tool reads the whole report again only when the replay confirms the finding. Thus the tool holds no trace while `conform` runs. Each checker report goes to a file, and the tool reads it as a stream.
The exit status 255 of `everystate` is not only a memory error. An evaluation error also gives 255. Only the text `java.lang.OutOfMemoryError` in the output of the checker gives the memory message. Another error is an error of the tool with the sentence of the checker.
The time limit `seconds` also covers the conversion. A conversion that passes it gives each check the time message, and no checker starts.

### 46. A start check that finds no run on a smaller world is not violated
`StandardStarts_<name>` asks whether some run starts an operation. A negative answer has no trace, and it holds only for the inputs of the world. The corpus study of stage 64 found that 3 of 4 such violations came from inputs that the world did not hold: a declared `array` result with only the empty array, an enum argument with only its first case, and `getVersion()` with only its maximum version. The audit world now gives a list with one element and each enum case up to 4 cases (else the first and the last). A start in which `getVersion()` returns its minimum version doubles the states of each class that calls it, because the recorded versions keep the two runs apart, and a long old branch makes the bound grow: one workflow went from 1.4 s and 107 MB to 3.5 s and 364 MB with 4 undetermined checks. An `int` start argument, or an `int` property of an object start argument or of an object result, gets 0 and 1. With 1 only, a universal check holds for a loop that adds the input to its counter, and the input 0 makes that loop endless (an import in chunks with the size 0). The cleaned state of decision 37 finds the cycle of such a loop, so `StandardFinishes` is `violated` and the other universal checks get a verdict. A universal `holds` is true only for the world of the audit, so each checked class of the report names that world (`world`) and the inputs that it does not hold (`uncovered`), and `audit --text` prints them as `World:` and `Not covered:`. The existence check is the only one that more runs can change from violated to holds. Thus only a violated `StandardStarts_<name>` gets a second pass with the minimum-version start. The other checks keep the maximum-version start, as for a run that starts after the change. When the tool itself makes the world smaller (one parameter at a time, a large enum, an object start argument or object result with one value for properties that have more alternatives, or the alternatives that it drops when a limit stops the first round), a start check without a run is `undetermined` and names the inputs that the world does not hold. A `violated` verdict must come from the world that the code declares, not from a cut that the tool made. The default world of `check` and of a rule-file case without the key `failures` is also a world that the tool made, so a start check without a run there is `undetermined` and asks for `failures` or `audit`.

### 47. An unknown condition takes both branches
A model describes the possible runs, so a condition on data that the model does not know has two answers, not zero. A model with such a condition carries a tape of answers in its state. The step function reads the next answer from the tape. Without an answer it stops and asks, and the workflow task runs again with `TRUE` and with `FALSE` at the end of the tape. Thus one input batch gives a set of next states, and the step function stays a function. A model without an unknown condition has the same text as before.
A new choice for each read is the default. It only adds runs, so it cannot give an incorrect `holds`, and the search of decision 57 prevents an incorrect `violated`. But two reads of one condition on unchanged data must agree, else the model has a run that PHP cannot have, for example a run that takes only one of two equal branches. Thus the model keeps an answer when a positive list proves that the data are the same (see [Unknown conditions](model.md#unknown-conditions)). A list of the writes that remove an answer is not sufficient: a clone, a list or an object of a library can change with no write that the converter sees. The answer lives in the field `remembered` of the state, because a handler or another coroutine can write a property. This field is not in the heap, so `Workflow`, the rules and the reports do not show it.
A branch on unknown data can hide a condition that is always false in the real program. Thus a violation that only runs with a choice show is not a proof, and the verdict is `possible`, not `violated`. When the first trace makes a choice, decision 57 tells whether the violation is certain. A check that must hold and has no violation in any run gives `holds`, because the choices contain each real run. The bound of 2 rounds of a loop is a bound of the search, as `maxOperations` is. At the third round the model discards the workflow task and marks the state with the loop, and no event follows. It does not leave the loop, because PHP does not leave it. An exit that the model invents hides each longer run: `StandardFinishes` holds for an endless loop, and a legal history with 3 rounds does not conform. With a marked state, a check without a violation or without a run is `undetermined`. A violation or a run that the search finds keeps its verdict.
`compatible` compares two texts of one condition. Equal text is not equal data: `$price > self::LIMIT` changes its answer when the constant changes. Thus the converter makes a digest of all that the condition reads, transitively, from the syntax tree. The digest contains no line, so moved code stays equal. It contains the order of an assignment and the condition, the headers around an assignment, and the number of equal calls before a call, because each of them can change the data. Two versions share an answer only when the text and the digest are equal. A digest that differs without a reason costs one `undetermined`. A digest that is equal without a reason gives an incorrect `compatible`.
The assumption that an operation of the workflow code raises no PHP error, or that a value fits a declared type, is the property that `StandardNoPhpError` checks. Thus this check is `undetermined`, not `holds`, when a run gets to such code. `holds` gives the exit code 0, and the only open question is the question of the check itself: `$order + 1` raises a `TypeError` when `$order` is an array. The message gives the condition of `holds` with each assumption of the model, not only the first of the run, because `holds` needs all of them. The first assumption of the run is in the field `assumed` of the state. Each other check keeps its verdict, because its property is different.
A library call that the model does not run has no such claim. To know which library call raises an error is to write the standard library of PHP again. The check tells about the code that the model ran, and the report lists each call that it did not run. One place in the converter makes this list: the place where a call expression gives an unknown value.

### 48. A shared variable is a cell of the heap
The converter puts a variable that a closure captures by reference into an entry `[value |-> ...]` of `heap`. The function and the closure keep the number of this entry. Thus each call of the function makes its own cell, and the closure does not need the scope that made it. The check that an update validator changes nothing compares only the entries that exist before the validator. A parameter by reference is not a cell: the converter inlines the method, and the parameter is a second name of the variable of the caller. `foreach` by reference becomes a loop over `array_keys($items)` that reads and writes `$items[$key]`. A form that needs a real alias of a property or an array element is refused.

### 49. An inlined call that can run again clears its variables
An inlined body keeps its variables in the scope of the caller, and each call site has one set of names. In a loop the second call can read a value of the first call. Thus the converter sets the local variables to `Null` at the start of an inlined body in a loop. A body that runs one time does not get this step.

### 50. A value stays in its block
The converter keeps a PHP value as a text that names a state of one block, for example `s1.scopes[c].vars.i`. A later block has its own states with the same names, so the same text can read a newer value there. Each such text carries the name of its block. When another block uses the text, the converter stores the value in a variable `held` at the end of the first block and reads this variable. It stores the largest complete expression, because a part of `IF $x = Null THEN … ELSE …` can fail alone. A text that names a whole state is refused in this place.

### 51. A verdict does not depend on the load of the computer
A limit in wall time gives different verdicts for the same code. On a loaded computer a search with 1.3 s of processor time took 15 s. Two audits of 45 classes with an empty cache gave 10 and 15 undetermined checks. Thus `seconds` counts the processor time of the thread that checks the class and of its checkers. The operating system gives this time: `proc_pid_rusage` or `/proc/<pid>/stat` while the checker runs, and `wait4` at its end. Each checker has one thread, because more threads use more processor time and memory for the same answer, and their number depends on the computer. The memory of a run depends only on the option `memory` and on the number of classes.
A stopped search is kept with the time that it had and with its memory. The same limits do not start it again. The tool charges the time of each kept run, else a warm run gets further than the first run and changes a verdict. A finished answer is used with each limit, thus a longer earlier run can give an answer that a short run alone does not find.
A checker that sleeps uses no processor time, so a wall time limit of 30 s plus 200 times its processor time stops it. Its message is different, and the cache does not keep this stop, because it tells nothing about the model. The tool starts the same run one more time. A stop of this type never gives `audit` a reason for a smaller world: `src/open.rs` keeps the reason of each `undetermined` outcome as a type, and the rounds of `audit` read only this type, not the message.
A search that needs almost exactly its limit can still change its verdict, because the processor time of one search changes a little from run to run.
A panic of the tool in one class is the error of this class. The panic hook ends the process only for a panic outside such a job.

### 52. A real server decides the rules of the environment
The environment of the model and of the oracle follows histories of a real Temporal server with the RoadRunner plugin. The files are in `tests/histories`, and `conform` accepts them. They corrected these rules. A child workflow answers a cancellation itself, and a child that is cancelled in the workflow task of its command never answers, so the workflow stays open. The start and the result of a child can come in one workflow task. This pair is one event of `batchSize`, because one operation makes it. The last attempt of an activity can time out. A signal to another workflow can fail. The model shows the hang of the unsent child, because this is what the SDK does.

### 53. `audit` starts with two events in a workflow task
Some defects need two events in one workflow task. With `batchSize` 2 the largest search has the same state count in 55 of 97 models of samples-php and features, because two events cannot occur there. Thus no static rule selects the bound: it saves no state. The cost is in few classes. CancellationScope of samples-php finishes in 13 seconds with one event and does not finish in 60 seconds with two. Thus a class that a limit stops goes back to one event, and the report names this bound beside the checks that hold. A violation from the search with two events stays, because its trace is a real run. `check` keeps the default 1, because the user selects its world.

### 54. A part of a type without a value makes the full value unknown
The first audit world gave `null` for `?Parcel` when the class had no value. Then code after `if ($parcel !== null)` was dead in the model, and the report said that nothing was missing. A value of a type is known to the tool only when each part of the type has a value: the class of a nullable object, each property without a default value and the documented elements of a list. Else the result or the argument is unknown data, and both branches of a condition on it run. This rule can give `possible` where the first world gave `violated` or `holds`. That is the correct direction: a world that names only a part of the values cannot prove a rule. A message with such an argument is also in the world. When the model cannot run the class with unknown data in a message, for example because a method of the unknown object writes a property, the command leaves out the message and names it, because a result for the other messages is better than a refusal.

### 55. An object varies in the properties that the code reads
One object for each result hides all code that depends on a status. A real approval process waits while the status is `Pending`, so with only the first case no run came to the code after the loop, and `StandardCanFinish` was a false alarm. All combinations of all properties are too many: a DTO with ten properties has thousands of them. Only a property that the code reads can change a run, so only these properties vary. The converter learns the names of these properties when it translates the class, and it translates the class again when it learns a new name. Up to 8 combinations are all in the world. Above this limit each value is present at least one time and `uncovered` names the missing combinations. `check` and `audit` use the same function for the values. `check` takes fewer objects, because the user can give `results`. An answer "no run" of `check` then depends on values that the tool chose, so it is `undetermined` and names the activity.

### 56. An abandoned child is open only until it starts
`ParentClosePolicy::Abandon` tells the server to keep the child when the parent closes. A parent that waits for the start of such a child and then finishes loses nothing, and real products use this form for detached work. The rule about open operations gave an alarm for each of them. The command of the child now has the field `abandoned`, and the rule does not count such a child after its start. A parent that finishes before the start of the child can lose it, so that case stays a violation.

### 57. The name of an operation is control, not data
A name selects the operation, and the rules speak about this name. Thus the model must know it, but not as one constant for each place in the code. A finite set is sufficient. The tool follows the origins of the expression back to the literals of the code: assignments, loops, lists, properties, arguments of the calls and enum cases. It calculates no value for this search. The model then compares the value of the run with each name of the set and starts the operation with the constant name. Thus the set can be too large without a wrong run. A set that is too small stops the model with an error in `KnownName` and never starts an operation with a wrong name.
A set with an origin that the tool cannot follow gets one more name, `some operation`. The result of this operation is unknown, so no branch after it is lost.
The search does not describe the functions of the PHP library. It uses one fact about a short list of functions: the result has only elements of the argument. A name from each other function is unknown.

### 58. The tool contains the classes of the SDK
A fresh clone has no `vendor`, and the tool never runs Composer. Without the SDK, `catch (\Throwable)` did not catch `ActivityFailure`, because the tool found no parent of this class. Then a correct refund got the answer "No run starts refund". A table of parents is not sufficient: the converter also reads the constants, the enum cases, the signatures and some bodies of the SDK, for example `Saga`. Thus `build.rs` puts the source of the SDK of this repository into the program, and `own_sdk.rs` gives it only when the project does not contain the package. `required_packages.php` holds the declarations of the promise and log packages that the SDK requires. The converter and the lint part ask `Project` for a class, and all other code does not know where the source is.
A class of a different package can also be absent. Then "is a" has three answers. It is true when a known parent gives it, false when all parents are known, and unknown in each other case. PHP permits one parent class, so an absent interface cannot make an exception a subclass of a known class.

### 59. A defect that each answer gives is certain
A run with a choice shows a defect, but the real data can give the other answer. The tool searches a game to decide this. The environment selects the events, and the data select the answer of each question. A defect is certain when the environment has a plan that gets to it for each answer. The search keeps a list of open states. One batch of events replaces a state by the states after each answer, and a state with the defect leaves the list. An empty list is a plan. The module is `src/game.tla`.

The proof has five sentences. The real data give one answer to each question of a run, so they are one player of the game. A plan wins against each player, so it wins against the real data. The plan is finite, because the search found it as a finite run, thus a loop without a defect never wins. Each step of the plan is a step of the model, and a state that a bound cut has no step. Thus the real workflow has a run with the defect, under the same assumptions as each other `violated`.

Two more simple tests are not correct. The first test gives all questions the answer `true` and then all questions the answer `false`:

```php
if ($first > 1) { $count++; }
if ($second > 1) { $count++; }
if ($count !== 1) { yield $stock->drop(); }
```

Both runs start `drop`, but the answers `true` and `false` do not. The second test changes one answer of the found run at a time and looks for a run to the defect from there:

```php
if ($first > 1) { yield $stock->drop(); } elseif ($second > 1) { yield $stock->drop(); }
```

After the other answer to the first question a run to `drop` exists, but it needs an answer to the second question. Thus all open states must be in one search.

The search is not complete. A question about old data that the workflow asks only after a race of events can have a certain defect that needs a different plan for each answer. The verdict then stays `possible`. A kind of failure that the code does not tell is not a move of the environment, so a plan cannot use it. An assumed failure of an activity is also not a move of the environment. The search has a limit of 3 seconds of processor time in the budget of the class: each certain answer in the real projects took less than 1.5 seconds.
