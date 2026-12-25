# Development

## The idea

An infected function makes each caller infected. The tool builds a table of the functions and a table of the calls, and lets the
infection go from the callee to the caller until nothing changes. The quality of the calls decides the result, not the spread.

## Parts

The dependency goes in one direction: `temporal` → `php` → `graph`.

| Folder | Duty |
|---|---|
| `src/graph` | Functions, calls, marks. The spread, the path, the undecided calls. It knows nothing about PHP or Temporal. |
| `src/php` | Reads the project with the crates of Mago and fills the tables. |
| `src/temporal` | Data about Temporal: the workflows, the borders, the table of infected functions. |
| `src/baseline` | Reads, writes and compares `twa-baseline.toml`. |
| `src/check.rs`, `src/lines.rs`, `src/report.rs`, `src/run.rs` | One run, from the folder to the text. |

## Graph

- A function has a name, a place and the function that contains it. A closure is a function.
- A call has a caller, a line, a target and the functions that it gives as arguments. A target is a set of functions, a parameter of
  the caller, or not known with a reason. Two indexes on the same rows give the calls of a function and the callers of a function.
- A mark is red, not known, or "calls its parameter N". A function such as `map` has the third mark: its caller becomes red when it
  gives a red function.
- `proof.rs` finds the red marks. A call is red when each of its targets is red.
- `walk.rs` finds the shortest path for the proven and for the possible marks. Each mark keeps the call that brought it.
- A set of marks only grows, so a cycle needs no special code.
- Do not search from the workflow down with saved answers. In a cycle this gives a false green.

## PHP

- Mago gives the classes, the functions and the type of each expression. `callee.rs` makes the target of a call from the type.
- A method of an interface or of a class with children has several targets.
- `rows.rs` makes a second row for an inherited method when the class of the object is exact, so `$this->x()` has one target.
- `development.rs` reads `composer.json` and `vendor/composer/installed.json`. A test class is not a target for the code of the program.
- `native.rs`: a built-in function calls its `callable` parameters.
- Do not follow values: no value of a property, no return value, no branch.
- Do not write a rule for one framework or for one project.

## Infected functions

The table is in `src/temporal/infected`, one file for each kind. To add a function, add its name to a row:

```rust
row("date gmdate idate").clean_with(1),
```

`clean_with(1)` means that the argument at position 1 makes the call clean, for example `date('Y', $timestamp)`.
A test makes sure that each name exists in PHP and that no name is there two times.

## Tests

```bash
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

| File | Tests |
|---|---|
| `tests/graph.rs`, `tests/undecided.rs` | The graph without PHP |
| `tests/php` | One test for each form of a call |
| `tests/workflows` | Small projects, the whole output of the program |
| `tests/infected.rs` | The table of infected functions |

Write the test first. Give each new form of a call one red and one green function.
