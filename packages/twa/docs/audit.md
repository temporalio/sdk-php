# Check a whole project

Run the determinism check and the standard checks without an options file.

```bash
twa audit --seconds 20 --memory 1024 tests/php/audit target/audit
```

The command searches the PSR-4 directories, the `classmap` paths and the `files` of the root Composer manifest. It skips vendor code.
It parses the PHP files that contain the text `WorkflowInterface` and finds the classes and interfaces with the attribute.
Then it parses the files that contain the short name of such a class or interface, until it finds no new name.
A workflow class declares the attribute, or it extends or implements a class or an interface that declares it.
The command skips an abstract class. Its concrete child classes are the workflows.
A file of `classmap` or `files` that the tool cannot parse is in the report with its path as the class name.
The model engine checks each workflow with the options `{"standard": true, "engine": "model", "alternatives": "types"}`.
It never executes the PHP code.

The world of each class holds each input that the code declares:

- Each signal method and each update method of the class is in `signals` or `updates`. Its arguments are the type
  alternatives of its parameter types. An object parameter gets one value from its public properties. A method with a
  parameter that has no value, for example a parameter without a type, is not in the world. `uncovered` names it, for
  example `the signal deliver`. Then a `StandardCanFinish` that finds no run is `undetermined`, and also a
  `StandardFinishes` whose run waits for ever: `The world does not hold the signal deliver.`. A run that a PHP error
  stops stays a violation of `StandardFinishes`.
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
- A declared `array` start argument, signal or update argument or result has two alternatives: the empty array and a list
  with one element. The element has the element type of the docblock, for example `@return int[]`, or else it is an integer.
- An `int` input has the alternatives 0 and 1. The inputs are the start arguments, the results of activities and child
  workflows, and the public `int` properties of an object start argument or of an object result. Each other start
  changes one argument or one property, and each other object result changes one property. A loop that adds such an
  input to its counter does not advance with 0, so the universal checks of that class become `undetermined` at the
  bound.
- An enum input has each case when the enum has up to 4 cases. A larger enum has its first and its last case. A public
  enum property of an object start argument is such an input too: each other start changes one property.
- Each `getVersion()` call returns its maximum version, as for a run that started after the change. All checks use this
  start. When a `StandardStarts_<name>` check is violated in a class that calls `Workflow::getVersion()`, the command
  checks it again with a start in which each `getVersion()` call returns its minimum version, as for a run that started
  before the change. If a run of that start starts the operation, the check holds, and the text report of its trace shows
  `start(...) with the minimum version of each getVersion() call`. The other checks do not use this start.
- When a limit stops the first round with these array, enum and int alternatives, the command drops them and checks the
  class again with the empty array, the first enum case of a start argument and one `int` value of a start argument or of
  an object. An enum result and an enum argument of a message keep the cases that they had in the first round. When the
  class has nothing to drop, the report keeps the first round.
- A `StandardStarts_<name>` check that finds no run is `undetermined`, not `violated`, when the tool made the world
  smaller: `No run starts <name> in the world of the audit. The world does not hold <inputs>.`. The inputs are each
  combination of the parameters of a message, the cases of an enum with more than 4 cases between its first and its last
  case, the other values of the properties of an object start argument or an object result (the world gives the object
  one value), the other elements of an array start argument, a variadic start argument or an array result, or the
  alternatives that the command dropped at the limit.
- `maxMessages` is the number of these methods. This bound limits the total. The same message can arrive more than once.
  When `StandardCanFinish` finds no run and the world has a signal or an update, the command runs only this check again
  with the double `maxMessages`, up to 8. A run that finishes gives `holds`, because more messages only add runs.
  If no run finishes, the check is `undetermined`, and the message gives the last complete `maxMessages`:
  `No run of the workflow finishes in the world of the audit with maxMessages = 8.`. It starts no new round after three times
  `--seconds`. The other checks keep the first `maxMessages`. A class without a signal and an update stays `violated`.
- Each activity and each child workflow has one failure in `failures` beside its type alternatives.
- The workflow gets no cancellation request. When an outcome is `undetermined`, or a `StandardStarts_` check is
  violated, and the class catches `CanceledFailure` or starts a cancellation scope with `Workflow::async`, the message
  ends with `The class handles a cancellation. Run check with the option cancellable.`.

- `--seconds <n>` is the option `seconds` of each round of the model checker runs of a class. The default is 20.
- `--memory <n>` is the memory budget of the whole command in megabytes. Each model checker run gets `n` minus the
  memory of the tool process, divided by the number of threads, as in [Limits of a run](usage.md#limits-of-a-run). The command
  plans one thread per 256 MB left after it subtracts the memory of the tool. It uses at least one thread, even if less
  than 256 MB remains. `test` uses the same rule for its parallel checks. The default is 1024.
- The first check of a class has `maxOperations` 8. When an outcome is `undetermined` because the bound stops a run,
  also for a check that found no violation, and no limit stopped a run, the command checks the class again with the double bound: 16, 32, and so on up to 512.
  It starts no new round after the class used three times `--seconds`.
- A class whose runs never end stays `undetermined`. The message gives the bound of the last round. When the bound 512
  still stops a run, the message ends with `Larger bounds up to 512 operations did not help.`.
- The report of a class contains the outcomes of the last round that no limit stopped, and the bound of that round.
  When the limit stops the first round, the report contains its outcomes. Only the first round samples runs after a limit,
  see [Limits of a run](usage.md#limits-of-a-run).
- Up to eight threads check the classes. Each class has a separate output directory under its namespace.

Read the JSON report on standard output. It lists the classes in name order, the source files, the lint findings,
the check outcomes, the bound `maxOperations` and the wall time `seconds` of each class.
A checked class also has the keys `world` and `uncovered`. `world` holds the inputs of the world that gave the outcomes:
`arguments` (a list of start arguments, or an object with one list for each start), `results` and `failures` (one list
for each activity and child workflow), `signals` and `updates` (one list of arguments for each delivery). After a limit,
it is the smaller world. `uncovered` lists the inputs that the world does not hold, in the words of the messages above,
and also `other int values`, `other float values`, `other strings`, `other elements of an array input` (also for a
signal argument or an object property), `a cancellation request` and the minimum versions of `getVersion()`. The
verdicts hold only for the world.
A class that the tool cannot check has an error message. The summary counts the concrete workflow classes, the checked
classes, the refusals, the findings, the violated checks and the undetermined checks. It also gives the total wall time `seconds`.

Put `--text` after `audit` to print a text report instead of JSON. It shows the classes in the order of the JSON report.
Each class has one block: the class name, the file and the engine, the lines `World:` and `Not covered:` of a checked
class, a line for each lint finding, the checks that do not hold as `check --text` prints them, and the line `<n> checks hold` for the other checks. A refused class has the line
`refused: <reason>`. The last line gives the numbers of the JSON summary without the wall time. The flag keeps the same
exit code.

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
  violated      StandardNoOpenOperationAtTheEnd: A run finishes with an open operation.
      In the last state of the trace: finished = true, open operation = true
      1. start()
         -> ExecuteActivity send() at src/Pending.php:24
         -> the workflow returns 1 at src/Pending.php:26
  5 checks hold
Example\Refused   src/Refused.php   engine: model
  refused: Unsupported variable argument of the built-in function similar_text(), which the model does not know in Refused.php:18. To check this code, give the option "engine": "run".

3 classes: 2 checked, 1 refused, 1 findings, 1 violated, 0 undetermined
```

The exit code is 1 for a finding or a violation. If there is none, it is 2 for a project error, for an error of a check,
for a project without a concrete workflow class and for a project where the tool refused each class.
If there is none of these, it is 3 when an outcome is `undetermined`, and else 0. When the tool checked at least one class,
the refused classes do not change the exit code. Check the refusal count even when the exit code is 0.
