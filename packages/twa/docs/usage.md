# Usage

## Install

The tool is a Rust program. Build it in a copy of this repository, because the build reads the classes of the SDK from
the folder `src` of the repository:

```bash
cargo install --path packages/twa
```

## Command

Check each workflow class of a Composer project:

```bash
twa lint <project>
```

Check one workflow class:

```bash
twa lint <project> 'App\Lint\DeepCallWorkflow'
```

`<project>` is the folder that contains `composer.json`. The folder `vendor` is not necessary. The tool contains the
classes of the SDK, of the promises and of the logger, and uses them when the project has no `vendor`. A project with
`vendor` gets more exact answers, because the tool also reads the packages.

The tool reads a class name as PHP does. A leading backslash is permitted, and the case of the letters is free.
Write the name with backslashes.

## Text output

The command prints a line with a mark for each workflow class. The findings of the class are below this line.

| Mark | Meaning |
|---|---|
| `red` | The class has a certain finding |
| `yellow` | The class has possible findings only |
| `grey` | The class has no finding, but the tool did not read each call |
| `green` | The class has no finding, and the tool read each call |

```text
red    App\Lint\DeepCallWorkflow
  workflows/Lint/Tax.php:11  clock  date()
    App\Lint\DeepCallWorkflow::run
      App\Lint\Pricing::total
        App\Lint\Tax::rate
          date()
    The time is different in a replay. Use Workflow::now().

Classes: 1 red, 0 yellow, 0 grey, 0 green. Not checked: 0. Findings: 1. Calls that were not read: 0.
```

- The first line of a finding has the file, the line, the code of the [rule](rules.md) and the construct.
- The tree shows the calls from a method of the workflow to the construct. Each level is one call.
- The last line tells what goes wrong and what to do.
- A finding is possible when it depends on a value that the tool does not know. The first line then names this value:

  ```text
  yellow App\Lint\MagicRead
    workflows/Lint/MagicRead.php:21  clock  time()  possible: the property missing through App\Lint\MagicRead::__get
  ```

- Two classes can reach the same construct. Each class then shows the finding. The summary counts it one time.

### Calls that were not read

The tool cannot follow each call, for example a call of a function that is absent. A finding does not contain an effect
of such a call. The class shows a line for each cause:

```text
grey   App\Callables\AbsentFunctionWorkflow
  workflows/Callables/AbsentFunctionWorkflow.php:20  not read  the function absent
```

The line has the first place, the cause, the number of the other places and the number of the calls on the result.

### Classes that were not checked

The tool writes a line to stderr for each workflow class that it cannot check. It checks the other classes.

```text
src/EmptyWorkflow.php:10: The class Example\EmptyWorkflow is not checked: it has the workflow attribute and no workflow method.
```

## JSON output

```bash
twa lint --json <project>
```

```json
{
  "classes": [
    {
      "class": "App\\Lint\\DeepCallWorkflow",
      "mark": "red"
    }
  ],
  "findings": [
    {
      "classes": [
        "App\\Lint\\DeepCallWorkflow"
      ],
      "rule": "clock",
      "construct": "date()",
      "reason": "wall clock",
      "message": "The time is different in a replay. Use Workflow::now().",
      "possible": false,
      "file": "workflows/Lint/Tax.php",
      "line": 11,
      "column": 16,
      "start": 132,
      "end": 136,
      "chain": [
        "App\\Lint\\DeepCallWorkflow::run",
        "App\\Lint\\Pricing::total",
        "App\\Lint\\Tax::rate"
      ]
    }
  ],
  "not_checked": [],
  "not_read": []
}
```

- `classes` has each class that the tool checked, with its mark.
- `findings` has each construct one time, in the order of the files and the places. `classes` has each workflow class that
  reaches the construct. `chain` starts at one of them.
- `possible` is `true` for a possible finding. The field `through` then names the value that the tool does not know.
- `file` is relative to the project. `line` and `column` give the start of the construct. `start` and `end` are its byte
  offsets in the file.
- `not_checked` has the class, the file, the line and the message of each class that the tool did not check.
- `not_read` has the cause, the places and the calls on the result of each call that the tool did not read.

## Exit codes

| Code | Meaning |
|---|---|
| 0 | No finding |
| 1 | One finding or more |
| 2 | An error, or a class that the tool did not check |

A call that was not read does not change the exit code.

## Classes that the tool finds

The tool finds a class at its PSR-4 path, or in a file that `classmap` or `files` of `composer.json` lists. When two files
declare a class, it reads the file that Composer loads.

A project can load its classes with an autoloader of its own. Thus the tool also finds a class in a `.php` file that
`composer.json` does not name.

- When two of these files declare one class, the tool names both files and does not check the workflow.
- The tool does not enter `vendor`, `node_modules`, `test`, `tests`, `stub`, `stubs`, links, and folders whose name starts
  with a dot.
- A folder with its own `composer.json` is another project. Give that folder as the project.
