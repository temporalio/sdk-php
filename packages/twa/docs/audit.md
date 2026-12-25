# Check a whole project

Run the determinism check and the standard checks without an options file.

```bash
twa audit --seconds 20 --memory 1024 tests/php/audit target/audit
```

The command searches the PSR-4 directories, the `classmap` paths and the `files` of the root Composer manifest. It skips vendor code.
It also searches the [files outside the autoload](usage.md#classes-outside-the-autoload). It reports the workflow classes of a test
folder only when the manifest names that folder.
A class of the project is also a workflow when the interface with the attribute is in an installed package.
It parses the PHP files that contain the text `WorkflowInterface` and finds the classes and interfaces with the attribute.
Then it parses the files that contain the short name of such a class or interface, until it finds no new name.
A workflow class declares the attribute, or it extends or implements a class or an interface that declares it.
The command skips an abstract class. Its concrete child classes are the workflows.
A file of `classmap` or `files`, or a file outside the autoload, that has such a name and that the tool cannot parse is
in the report with its path as the class name.
The tool checks each workflow with the options `{"standard": true, "alternatives": "types"}`.
It never executes the PHP code.

The world of each class holds each input that the code declares:

- Each signal method and each update method of the class is in `signals` or `updates`. Its arguments are the type
  alternatives of its parameter types. A parameter that has no value, for example a parameter without a type, gets a
  value that the model does not know, see [Unknown conditions](model.md#unknown-conditions). When the model cannot run
  the class with this value, the command leaves the message out and checks the class again. `uncovered` names the
  message, for example `the signal deliver`. Then a `StandardCanFinish` that finds no run is `undetermined`, and also a
  `StandardFinishes` whose run waits for ever: `The world does not hold the signal deliver.`. A run that a PHP error
  stops stays a violation of `StandardFinishes`.
- A handler that the code registers is in the world as a declared handler. A dynamic handler gets each name that it
  compares with a constant and the name `other`. Its values have the types of its `getValue()` calls. A name that the
  code calculates is in `uncovered`.
- The world changes one parameter of a message at a time. The first message has the first alternative of each
  parameter. Each other message changes one parameter to one of its other alternatives. Thus the number of messages is
  the sum of the alternatives, not their product. A class with such a message gets the field `hint` in the report:
  `The world changes one parameter of a message at a time. Run check with the option signals or updates for all combinations.`.
- An integer or a string constant that the code compares directly with an input joins the alternatives of that input.
  The inputs are the start arguments, the arguments of signals and updates, and the results of activities and child
  workflows. The comparisons are `==`, `===`, `!=`, `!==`, `<`, `<=`, `>`, `>=`, a `match` arm, a `case` of `switch` and
  `in_array` with a literal list. An order comparison also adds the neighbour value on the other side of the constant:
  `$value >= 7` adds 7 and 6. Only a comparison of the input itself, or of a variable that holds the input directly, counts.
  Each start constant gives one more start of the workflow beside the start with the default values. A trace shows the
  values of the start arguments.
- A result of an activity or a child workflow that is the argument of `from()` of an enum has the backing values of the
  cases as its alternatives, because each other value raises a `ValueError` that comes from the world and not from the
  code. For `tryFrom()` these values join the default value. The await can also be on a scope of `Workflow::async()` that
  returns the result. Of an enum with more than four cases the world has the first and the last value.
- A type does not list each text and each array element. Thus the world has no invented text for a result of an activity
  or a child workflow. Such a text is a value that the model does not know, see
  [Unknown conditions](model.md#unknown-conditions). A branch on it takes both answers, so the verdict is `possible`.
  This is also the rule for a text property of an object, for a text key of an array, and for each array element without
  a docblock type. The world still has `null` for a nullable text. A text that the code compares directly with a constant
  keeps its known values.
- A start argument and an argument of a signal or an update have an invented text. Thus a text argument that a helper method
  compares with a constant can hide a branch: the check then gives `holds` for a branch that the world never takes. Give the
  option `signals` or `updates` of `check` with the text.
- A declared `array` start argument, signal or update argument or result has two alternatives: the empty array and a list
  with one element. The element of an activity result has the element type of `@return` of the method when it is `int`,
  `string`, `bool` or a list, for example `@return list<string>`. Each other element of a start argument or of an argument
  of a signal or an update is an integer.
  An element or an activity result with the docblock type `array{sku: string, units: int}` has a value for each of these keys.
- An `int` input has the alternatives 0 and 1. A loop that adds such an input to its counter does not advance with 0, so
  the universal checks of that class become `undetermined` at the bound.
- An enum input has each case when the enum has up to 4 cases. A larger enum has its first and its last case.
- An object of a class of the project has one value for each of these alternatives of a public property: each case of
  an enum (up to 4 cases, else the first and the last case), `true` and `false`, the integers 0 and 1, the empty array
  and a list with one element, and one value for another type. A nullable property also has `null`. For a start argument
  and a result, only the properties that the code reads change.
- When the object has at most 8 combinations of these alternatives, the world holds each combination. Else each value of
  each property is in the world at least one time: one object has the first values, and each other object changes one
  property. Then `uncovered` contains `each combination of the properties of <Class>`.
- When a part of a type has no value, the full value is a value that the model does not know, also when the type is
  nullable. `null` alone is not the world of `?Parcel`. The parts are the class of a nullable object, a property without
  a default value, and the class of the elements of a documented list, for example `@var list<Parcel>`.
- When no limit stopped the first world, the command can make one more world. An outcome of this world replaces the
  outcome of the first world only when it finds more: a violation, or a run that a `StandardStarts_<name>` or
  `StandardCanFinish` check looks for. `world` and `uncovered` stay those of the first world.
- When a limit stops the last round and a message has an argument that the tool does not know, the command makes one more world
  without this message. This world is smaller, so its search gets further. An outcome of this world replaces an outcome in
  the same way, but not the outcome of `StandardFinishes`, because the message can end the wait.
- The world with pairs finds the defects that need two parallel operations. The command makes it when the first world has an
  `int` or an array input. In this world an `int` input has the alternatives 1 and 2, and an
  array input is empty or has two different elements. An array property of an
  object is such an array too, and an activity result with a docblock type such as `list<string>`. A message of such an outcome ends with
  `The run needs a list with two elements or the integer 2 in an input.`. The trace shows the values.
- Each `getVersion()` call returns its maximum version, as for a run that started after the change. All checks use this
  start. When a `StandardStarts_<name>` check is violated in a class that calls `Workflow::getVersion()`, the command
  checks it again with a start in which each `getVersion()` call returns its minimum version, as for a run that started
  before the change. If a run of that start starts the operation, the check holds, and the text report of its trace shows
  `start(...) with the minimum version of each getVersion() call`. The other checks do not use this start.
- When checks stay open also with one event in a batch and these array, enum and int alternatives, the command drops them
  and checks the open checks again with the empty array, the first enum case of a start argument and one `int` value
  of a start argument. An object then has only a small number of values, in which each value of each property is present
  at least one time. An enum result and an enum argument of a message keep the cases that they had in the first round. When the
  class has nothing to drop, there is no such round.
- A `StandardStarts_<name>` check that finds no run is `undetermined`, not `violated`, when the tool made the world
  smaller: `No run starts <name> in the world of the audit. The world does not hold <inputs>.`. The inputs are each
  combination of the parameters of a message, the cases of an enum with more than 4 cases between its first and its last
  case, the other values or combinations of the properties of an object start argument or an object result, the other elements of an array start argument, a variadic start argument or an array result, or the
  alternatives that the command dropped at the limit.
- `maxMessages` is the number of these methods. This bound limits the total. The same message can arrive more than once.
  When `StandardCanFinish` finds no run and the world has a signal or an update, the command runs only this check again
  with the double `maxMessages`, up to 8. A run that finishes gives `holds`, because more messages only add runs.
  If no run finishes, the check is `undetermined`, and the message gives the last complete `maxMessages`:
  `No run of the workflow finishes in the world of the audit with maxMessages = 8.`. It starts no new round after three times
  `--seconds`. The other checks keep the first `maxMessages`. When the world does not hold a declared signal or update,
  the message of `StandardFinishes` names it in place of the advice about `maxMessages`. When a run is
  still open after these messages, `StandardFinishes` gets a second search in which each message of the world arrives
  (see [Standard checks](rules.md#standard-checks)). When a run is open also there, the check is `undetermined`. A class without a signal and an update stays `violated`.
- Each activity and each child workflow has the failure `{}` in `failures` beside its type alternatives. The kind of this
  failure is not known. The model takes each kind that the class asks for, see
  [Failures of operations](model.md#failures-of-operations). When the retries of an activity have no end, this failure can
  be an assumption. A violation that needs it is then `possible`.
- The first world has no cancellation request. After it, a class with a `catch` that catches `CanceledFailure`, with a
  `finally` or with a scope of `Workflow::async` or `Workflow::asyncDetached` gets a second world with a cancellation
  request. The second world does not start when a limit stopped the first world. It does this work:
  - It runs each `StandardStarts_<name>` check that does not hold in the first world, with the failures of the
    operations. A run that starts the operation gives `holds`. `violated` means that no run of the two
    worlds starts it.
  - It runs `StandardFinishesAfterCancel` and `StandardCleanupRunsAfterCancel`. This part has no failures of the
    operations, because the two together make a large class too expensive.
  - Each part doubles the bound and goes to a weaker world as the first part does. When the bound `maxOperations` left an outcome of the first world
    `undetermined`, each part has only the bound 8.
- In a different class the cancellation of an activity or a
  timer ends the run, so the command does not spend time on it. Such a class can still wait for ever after a
  cancellation, for example in a `Deferred`, or catch it in the `ActivityFailure` of an activity with
  `WaitCancellationCompleted`. Run `check` with the option `cancellable` for this case.
- A workflow can be endless by design, for example a subscription with `while (true)` that only a cancellation ends. When
  `StandardFinishes` is violated and `StandardFinishesAfterCancel` holds, the command makes two more searches. The first
  one looks for a run that stops: the code waits, no operation is open and no message of the world wakes the run, or PHP
  raises an error. The second one looks for a run that ends without a cancellation and without a failure of an
  operation. When neither search finds a run, `StandardFinishes` and `StandardCanFinish` hold with the message
  `Only a cancellation request ends a run in which no operation fails. StandardFinishesAfterCancel tells whether each run ends after it.`.
  When one of them finds a run or does not finish, the violation stays.
- When a limit stopped the first world, the class catches `CanceledFailure` or starts a cancellation scope with
  `Workflow::async`, and an outcome is `undetermined` or a `StandardStarts_` check is violated, the message
  ends with `The class handles a cancellation. Run check with the option cancellable.`.

- `--seconds <n>` is the option `seconds` of each round of the model checker runs of a class. The default is 20.
- `--memory <n>` is the memory budget of the whole command in megabytes. Each model checker run gets `n` minus
  64 MB for the tool, divided by the number of planned threads, as in [Limits of a run](usage.md#limits-of-a-run). The command
  plans one thread per 256 MB of the rest, at most 8 and at most one for each class. It plans at least one thread. A computer
  with fewer cores starts fewer threads, but the memory of each run stays the same. `test` uses the same rule for its parallel checks. The default is 1024.
- The first check of a class has `maxOperations` 8. When an outcome is `undetermined` because the bound stops a run,
  also for a check that found no violation, and no limit stopped a run, the command checks the open checks again with the double bound: 16, 32, and so on up to 512.
  It starts no new round in a world after the world used three times `--seconds`.
- After the first round, the command checks the open checks one time more with no bound on a cleaned model, which joins the
  states that have the same future. See decision 37 in [design.md](design.md). This search has at most a quarter of the time of a
  round. `maxOperations` is `null` in the report when no check stays open and this search gave an answer. A `possible`
  outcome of this search stays open for the larger bounds, because they can show that the violation depends on no answer.
- A loop with no way out violates `StandardFinishes`. The trace shows the cycle one time and ends with
  `(the run repeats the workflow tasks 2 to 3 for ever)`. The message tells what ends the loop, for example
  `The run repeats timer in Endless.php:18 for ever. Only a cancellation ends it.`. `StandardCanFinish` gives the same reason
  when no run finishes.
- A loop that ends when an operation returns a value holds with an assumption. `audit --text` shows it after the checks:
  `assumption: Each loop of the workflow ends, because isReady returns true at some time.`.
- A variable that changes in each round of a loop, for example `$page++`, gives no end of the states. The outcomes stay
  `undetermined` and the message names the variable.
- When the cleaned model gives no answer, the check stays `undetermined`. The message gives the bound of the last round. When the bound 512
  still stops a run, the message ends with `Larger bounds up to 512 operations did not help.`. In a class with more than
  one start, the message also names the start of the run that the bound stopped: `The run begins with
  start({"total":1,"size":0}).`. For the other starts, look at the options `arguments`.
- A workflow task has at most two events (`batchSize` 2). When this world cannot go deeper, because a limit stopped a round or the
  time is used, the command goes to the next weaker world: first one event in a batch, then also without the array, enum
  and int alternatives. It checks only the open checks there. It starts with the bound that the limit stopped, or with the double bound
  after a complete round.
  After a complete round with the bound 512 it goes to no weaker world: the class has a run with more operations, and a weaker
  world can hide the input that causes it.
  A check with the verdict `error` is open too.
- A round in a weaker world has at most the time of the longest complete round in the stronger worlds of the class, rounded down to whole seconds, but not less than 15 % of `--seconds`.
  An audit with a smaller `--seconds` that needs the weaker world has no more time than this, so it finds nothing more there.
- The later searches of a class (the minimum versions, more messages, the cancellation request) do the bound 8 in the world of
  the class. Then they go directly to the weakest world that gave an answer in the first search.
- More time or memory does not give a weaker answer, with one exception: a shorter audit can give `holds` for the world without the
  alternatives, and a longer audit completes the bound 512 with them and finds a longer run. Then the check is `undetermined`. An answer stays when a later round stops at a limit. An open check of a weaker world does not
  replace the answer of a stronger world. A violation that the search with two events found stays in the report.
- `batchSize`, `maxOperations`, `world` and `uncovered` of a class belong to the first world with a complete first round, and to the
  last bound that gave an answer in it. When no first round is complete, they belong to the last world. When this world has one event, the
  line of the checks that hold ends with `with one event in a batch`.
- An answer of a weaker world than the world of the class has its limits in the message:
  `This answer is for one event in a batch and maxOperations = 16.`. When the world also dropped alternatives, the message
  continues with `The world does not hold each array with an element, enum case and int value that the tool dropped at the limit.`.
- A run that the wall time limit stops two times leaves its check `undetermined`. The command does not go to a weaker world for this check.
- Only the first bound samples runs after a limit, see [Limits of a run](usage.md#limits-of-a-run).
- An internal error of the tool in one class is the `error` of this class. The other classes finish.
- Up to eight threads check the classes. Each class has a separate output directory under its namespace.

Read the JSON report on standard output. It lists the classes in name order, the source files, the lint findings,
the check outcomes, the bounds `maxOperations` and `batchSize`, and the wall time `seconds` of each class.
A checked class also has the keys `world` and `uncovered`. `world` holds the inputs of the world that gave the outcomes:
`arguments` (a list of start arguments, or an object with one list for each start), `results` and `failures` (one list
for each activity and child workflow), `signals` and `updates` (one list of arguments for each delivery). After a limit,
it is the smaller world. The key `unknown` of `world` names the inputs that the model does not know: `arguments`, `results`,
`signals` and `updates`. The text report shows them as `start($parcel = a value that the model does not know)` and
`parcel returns a value that the model does not know or fails`. `uncovered` lists the inputs that the world does not hold, in the words of the messages above,
and also `other int values`, `other strings`, `other elements of an array input` (also for a
signal argument or an object property), the unknown name of a signal,
`a cancellation request` (with the exceptions of the second world) and the minimum versions of `getVersion()`. The
verdicts hold only for the world.
A class that the tool cannot check has an error message. When `lint` cannot read a class, the class has the key `notLinted`
with the reason, and the text report has the line `not linted: <reason>`. The summary counts the concrete workflow classes, the checked
classes, the refusals, the findings, the violated checks, the undetermined checks and, when there are some, the possible checks (`possible`). It also gives the total wall time `seconds`.

Put `--text` after `audit` to print a text report instead of JSON. It shows the classes in the order of the JSON report.
Each class has one block: the class name and the file, the lines `World:` and `Not covered:` of a checked
class, a line for each lint finding (`possible finding` when it depends on a value that the tool does not know), the checks that do not hold or have a message as `check --text` prints them, and the line `<n> checks hold` for the other checks. A line `assumption: <text>` for each
assumption of the model follows, also when each check holds. A refused class has the line
`refused: <reason>`. The last line gives the numbers of the JSON summary without the wall time. The flag keeps the same
exit code.
When the same claims stay open in the check `StandardNoPhpError` of two or more classes, one line before the summary gives them, for example
`9 checks StandardNoPhpError hold if the call of config() raises no PHP error.`
Then one line for each class, or for each group of classes with equal lists, names the library calls that the model did not run, for example
`The model did not run these library calls in 9 classes: CarbonInterval::divide() and array_chunk().` The JSON report gives each call with its
file and line in the field `libraryCalls` of the class.

```bash
twa audit --text tests/php/audit target/audit
```

```text
Example\Clean   src/Clean.php
  World: start()
  Not covered: nothing
  5 checks hold
Example\Pending   src/Pending.php
  World: start(); send returns 0 or 1 or fails
  Not covered: other int values
  finding: Workflow code uses Temporal\Workflow::executeActivity() (dropped promise) in src/Pending.php:24.
  violated      StandardNoOpenOperationAtTheEnd: A run finishes with an open operation.
      In the last state of the trace: finished = true, open operation = true
      1. start()
         -> ExecuteActivity send() at src/Pending.php:24
         -> the workflow returns 1 at src/Pending.php:26
  5 checks hold
Example\Refused   src/Refused.php
  refused: Unsupported variable argument of the built-in function similar_text(), which the model does not know in Refused.php:18.

3 classes: 2 checked, 1 refused, 1 findings, 1 violated, 0 undetermined
```

The exit code is 1 for a finding or a violation. If there is none, it is 2 for a project error, for an error of a check,
for a project without a concrete workflow class and for a project where the tool refused each class.
If there is none of these, it is 3 when an outcome is `undetermined` or `possible`, and else 0. When the tool checked at least one class,
the refused classes do not change the exit code. Check the refusal count even when the exit code is 0.
