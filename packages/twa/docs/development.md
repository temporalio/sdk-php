# Development

## Layers

Each crate knows only the crates above it in this table.

| Crate | Content |
|---|---|
| `crates/twa-ir` | The graph of a program: blocks, steps and values. The engine that computes the values that can reach each step, and the questions to its result. It knows no language and no SDK |
| `crates/twa-php` | PHP: the parser, the index of a project, the conversion of the source to the graph, and the effects of the functions and classes of PHP and of packages |
| `crates/twa-temporal` | The SDK: one row for each method, the workflow classes, the entries of a workflow, and the open of a project |
| `crates/twa-lint` | The facts of one workflow, one file for each rule, the list of the rules, and the report |
| `src` | The command line: the arguments, the text output and the JSON output. It has no analysis |

One run goes through these steps:

1. `project::open` of `twa-temporal` reads `composer.json` and makes the index of the classes.
2. `Workflow::of` of `twa-temporal` finds the workflow method, the handlers and the input of a class.
3. The engine of `twa-ir` follows the values from the entries of the workflow. `crates/twa-lint/src/facts` keeps its answers.
4. Each rule in `RULES` reads these facts and gives findings. A rule does not read the source.
5. `crates/twa-lint/src/report` adds the place in the project, the chain of the calls and the calls that were not read.

## Add a rule

1. Write one file in `crates/twa-lint/src/rules`. It has one type that implements the trait `Rule`:

   - `definition` gives the code in kebab case, the reason and the message for the reader. `covers_packages` tells if the
     rule also reports the code of packages.
   - `check` reads the facts and gives the findings.

2. Add one line to `RULES` in `crates/twa-lint/src/rules/mod.rs`.
3. Add a row and a section to [rules.md](rules.md). A test compares the document with `RULES`.
4. Write a workflow for the test in `tests/php/workflows/Lint`, or a source text in `crates/twa-lint/tests/suite/flow`.

Do not write a rule for the form of the code. A rule for `$a = time()` that does not see `$f = 'time'; $f()` is wrong.
When the engine does not know a value, the finding is possible, or the call is in the list of the calls that were not read.

## Add an effect

- A PHP function gets its row in `crates/twa-php/src/language/functions`. A class of a package gets its row in
  `crates/twa-php/src/language/libraries`. The row names the effect, for example `Clock`, and the arguments that decide it.
- A method of the SDK gets its row in `crates/twa-temporal/src/sdk`. A method with no row has an answer in
  `crates/twa-temporal/tests/answers.txt`. A test fails when a method of the SDK has none of the two.

The rules need no change.

## Tests

```bash
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

The build and the tests read the folder `src` of this repository. They need no `vendor` folder and no PHP.

`.cargo/config.toml` stops each test program after 60 seconds. When a program needs more time, make its tests smaller or divide
them. Do not increase the limit.

| Folder | Content |
|---|---|
| `tests/suite` | The command: the text output, the JSON output, the errors and the exit codes |
| `tests/php` | The workflows that the tests read |
| `crates/twa-lint/tests/suite/fixtures` | The findings in the workflows of `tests/php/workflows/Lint` |
| `crates/twa-lint/tests/suite/flow` | The findings in a source text of the test |
| `crates/twa-lint/tests/suite/project.rs` | The classes of a project, the classes that were not checked and the class names |
| `crates/twa-lint/tests/suite/layers.rs` | The names that a layer must not know |
| `crates/twa-temporal/tests/suite` | The rows of the SDK, the project and the workflow classes |
