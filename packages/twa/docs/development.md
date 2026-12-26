# Development

## The idea

An infected function makes each caller infected. The tool builds a table of the functions and a table of the calls, and lets the
infection go from the callee to the caller until nothing changes. The quality of the calls decides the result, not the spread.

## Parts

The dependency goes in one direction: `temporal` → `php` → `flow` → `graph`. Only `src/temporal/steps` and `src/orders` use `model`.

`temporal` makes a `Program` from the project. The check, the baseline and the report read only the `Program`, so they do not know the
language of the project.

| Folder | Duty |
|---|---|
| `src/graph` | Functions, calls, marks. The spread, the path, the undecided calls. It knows nothing about PHP or Temporal. |
| `src/flow` | The control flow of a function as a tree. It knows nothing about PHP or Temporal. |
| `src/php` | Reads the project with the crates of Mago and fills the tables. `src/php/flow` makes the trees. |
| `src/ir` | The records of a driver and their reader. It knows nothing about a language or Temporal. |
| `src/temporal` | Data about Temporal: the workflows, the borders, the table of infected functions. |
| `src/temporal/go` | The same data for Go, and the way from the records to a `Program`. |
| `src/program.rs`, `src/kind.rs` | The input of a check: the graph, the own functions, the workflows, the infected functions with their kind, the lines of the source. |
| `src/baseline` | Reads, writes and compares `twa-baseline.toml`. |
| `src/model` | Finds the errors that need a special order of events. It knows nothing about PHP and uses no other folder. |
| `src/temporal/steps` | Makes the model of a workflow from the trees of its functions. |
| `src/orders` | The command `twa model`: the answers for each workflow and their text. |
| `drivers/go` | A Go program that reads a Go project and writes the IR. |
| `src/check.rs`, `src/lines.rs`, `src/report.rs`, `src/report`, `src/run.rs` | One run, from the folder to the text. |

## Graph

- A function has a name, a place and the function that contains it. A closure is a function. The default value of a parameter is a
  function too.
- A call has a caller, a line, a target and the functions that it gives as arguments. A target is a set of functions, a parameter of
  the caller, or not known with a reason. Two indexes on the same rows give the calls of a function and the callers of a function.
- A mark is red, not known, or "calls its parameter N". A function such as `map` has the third mark: its caller becomes red when it
  gives a red function.
- `proof.rs` finds the red marks. A call is red when each of its targets is red.
- `walk.rs` finds the shortest path for the proven and for the possible marks. Each mark keeps the call that brought it.
- `red.rs` finds the red lines of a root. It goes from the root through the red calls into the functions of the project, the nearest
  first. A red call with a target that is not a red function of the project, or that is infected itself, is a red line. The way keeps the
  causes, and `path_along` makes the steps from them. A red root of a package can have no red line, then the report shows its path.
- A set of marks only grows, so a cycle needs no special code.
- Do not search from the workflow down with saved answers. In a cycle this gives a false green.

## Flow

The graph tells which function calls which function. The tree of a function tells the order. `Project::tree` gives the tree of each
function of the project, not of the packages. Only `twa model` uses the trees.

- A step has a line and an action: call, yield, write, choice, switch, loop, `try`, return, throw, break, continue, label, jump or
  not known. The steps are in the order in which PHP runs them.
- A call has the number of its site in the function. `Graph::calls_at(function, site)` gives the rows of this site: first the rows of
  the default values, then the call itself. A method has one tree and can have several rows for its exact classes. The number is the
  same for each of them, so give the row that you examine, and the targets are those of its class.
- A value is a link: the result of a call or of a yield, a name, an item of a value, a list, a function, plain or not known. Plain is a
  number, a text, a truth value or null: it can never be an operation. There is no data in a value.
- A write gives a name a new value, or it adds an item. `$x->next = a()` adds an item to `$x`, so `$x->next` is an item of `$x`.
- When the branches of `?:`, `??` or `match` give different values, each branch writes its value into a made name.
- A question of a choice has a key, the names and the calls that it reads, and the answer that makes the test true. The key of
  `$x`, `!$x` and `empty($x)` is `$x`. The key of `isset($x)`, `$x ?? ...`, `$x?->...` and `$x !== null` is `$x === null`.
- A test keeps `&&` and `||`, because the second part runs only after the first one. The steps of the second part are in its check.
- A switch falls from one case into the next one. A break and a continue count the loops and the switches. A `continue` that PHP
  uses as a break of a switch is a break.
- `throw $e` in the catch that got `$e` is the caught error, until the code writes `$e`. The number tells how many catches it is away.
- After a call with a reference the name is not known. A function of PHP that takes a list by reference, for example `sort()`, keeps
  the items.
- A step that is not known has a reason. It is there for `eval`, `exit`, a reference with a second name, a name that is a value, and a
  call that has no place in the tree.

`src/php/flow` goes one more time over each function of the project, directly after `body.rs`. It needs the calls that `body.rs`
found, and it finds them with the place of their text. So the two duties are in two files.

## Report

- `method.rs` makes the text of one root. The order of the roots is the order of the report, and `Methods` keeps what is told already.
- `line.rs` divides the path of a line into the way from the root to the line and the steps from the line to the infected function.
- `groups.rs` puts the lines with one description together, and the lines that a root before described.
- `told.rs` keeps the steps. The steps in the code of the project are always there. Equal steps in a package are there one time in the
  report. The way to a function is there one time in a root.

## PHP

- Mago gives the classes, the functions and the type of each expression. `callee.rs` makes the target of a call from the type.
- A method of an interface or of a class with children has several targets.
- `rows.rs` makes a second row for an inherited method when the class of the object is exact, so `$this->x()` has one target.
- `development.rs` reads `composer.json` and `vendor/composer/installed.json`. A test class is not a target for the code of the program.
- `native.rs`: a built-in function calls its `callable` parameters. A function of a closed package (`Borders::is_closed`) calls its
  `callable` and `\Closure` parameters, and its body is not examined. The closed packages are in `src/temporal/closed.rs`.
- `parameter.rs` looks at the documented type and at the declared type. The documented type can be an alias, which hides the
  `callable`.
- `clean_object.rs`: a method is clean when its object is directly the call of a function in `Borders::gives_a_clean_object`.
- A `@method` line of a closed package is a function, so `$date->isCurrentMonth()` has a name in the table and not `__call`.
- `defaults.rs`: PHP runs the default value of a parameter in the call that does not give the argument. So the calls in the default
  value belong to a function of their own, with the name of the function that has the parameter. A call without the argument has a
  second row with the same line. The target of this row is the default value, or the function itself when a target has no default
  value at this position.
  - `filled.rs` keeps the parameters that a call fills: the number of positions, the names, and an unpacked array.
  - After an unpacked array, and for a function that is given as an argument, the default value can run. The row has the target
    "the default value or nothing", so it is possible and never proven.
  - The default values of a root function are rows of this root function, because the input of a workflow can have fewer arguments.
- `static_access.rs` collects each read and each write of a static property or a static variable in the code of the project.
  `static_state.rs` makes a function without a body for each one with a write, and a call of it for each read. The class that
  declares the property gives the name. A static variable of a closure is not shared, because each closure object has its own.
- `implicit` makes a call for each function that PHP runs without a call in the source. `mod.rs` maps the syntax to the function,
  `magic.rs` has the names, `value.rs` finds the target from the type.
  - `steps.rs` keeps how the code uses `$object['key']` and `$object->name`: exists, read, write or remove. The outer expression
    comes first, so it tells the use of the inner one.
  - `magic_of_items` in `arguments.rs` has the built-in functions that convert the items of an array. The declared type of the
    parameter gives the other conversions, for example `count()` and `strlen()`.
  - A walk calls all methods of `Iterator`, also `key()` without a key in the source.
  - `print`, `exit`, `<`, `var_dump()`, `__sleep()` and `Serializable` are not there: 48 real projects have at most 13 calls of each.
- Do not follow values: no value of a property, no return value, no branch.
- Do not write a rule for one framework or for one project. Carbon, Ramsey UUID and `React\Promise` are the exceptions, because the
  SDK installs them.

## IR

A driver reads the code of one language and writes the IR: the functions and the calls of a project. The core reads the IR and never
the code. A driver has no rule: it does not know Temporal, and it does not know which function is infected.

The IR is JSON Lines. The first line is `{"ir":1,"language":"go"}`. Each other line has one record:

| Record | Fields |
|---|---|
| `function` | `name`, `package`, `origin` (`own`, `standard`, `module`), `file`, `line`, `container` for a closure, `parameters` for an own function: the names of each type with all steps of its aliases |
| `function` for a method of an interface | also `interface` and `implementations`: all methods that a value of this interface can have |
| `call` | `caller`, `name`, `line`, `text` in own functions, `target`, `arguments`, `ignored` |
| `stored` | `caller`, `into`, `package`, `position`, `line`, `text`, `value`, `ignored`: the function puts a function where the driver does not follow it |
| `error` | `package`, `file`, `line`, `text`: the first error of a package. The other records of the package are there |

- The number of a function is the number of its `function` record, from 0. A record can name a function that comes later.
- A target, an argument and a stored value have the same form. Empty is a nil function or an empty list.
- A list, an array or a map of functions has the value of all its elements. `option()` for an element of the parameter `options` has the
  target `parameters`, and all variadic arguments have the position of the last parameter.

  | Field | The value is |
  |---|---|
  | `functions` | One of these functions |
  | `parameters` | `[[1,2]]`: the parameter 2 of the function 1, which is the caller or contains it |
  | `results` | `[[1,2]]`: the result 2 of a call of the function 1 |
  | `unknown` | Not known: from a `field`, an `element`, a `channel`, a `result` of a function that is not known, or a different `value` |

- `into` is `field`, `element`, `channel`, `result` with its `position`, `interface` when the place has an interface type, or `value`.
  When the place is a field, `package` is the package that declares it.
- Each `return` of a function or a list of functions has a `stored` record with `into` `result`, also when the value is empty or not known.
  A function without such a record has no body, never returns, or has a result of a different type: its result is not known.
- `go statement`, `channel send`, `channel receive`, `channel range` and `map range` are calls of functions with these names.
- A read of a package variable is a call of a function with the name of the variable. The arguments of the driver are the names.
- `ignored` tells that the call is below a comment `//workflowcheck:ignore`.

## The driver for Go

`drivers/go` uses only the standard library of Go. It runs in the folder of the project:

```bash
cd drivers/go && GOWORK=off CGO_ENABLED=0 go build -o /tmp/twa-go-driver .
cd <project> && /tmp/twa-go-driver os.Stdout crypto/rand.Reader > project.ir
```

| File | Duty |
|---|---|
| `list.go` | `go list` gives the packages, also with `go.work`, `replace`, `vendor` and `GOFLAGS` |
| `program.go`, `unit.go` | Reads and checks each package after its imports, many at the same time. The syntax trees go away after the walk |
| `declare.go`, `walk.go` | The functions and the calls of one package |
| `value.go`, `store.go`, `construct.go` | Which functions an expression can be, where the code puts a function, the constructs |
| `interfaces.go`, `alike.go` | The methods for each interface |
| `write.go` | Goes from the own functions to all functions that they can reach, and writes the records |

- A name has all functions that the code of the program puts into it. This is true for local names and for package variables. After
  `&name` the value is also not known.
- The methods of an interface come from the type of the value: `(io.Writer).Write` of a `hash.Hash` has only the types with all
  methods of `hash.Hash`. A type with an embedded interface gives the methods of this interface.
- A generic function is there one time. A type parameter agrees with each type, so a generic interface can have too many methods.
- The start value of a package variable is a function with the name of the variable.
- `ast.NewCommentMap` decides which code an ignore comment is for, as in `workflowcheck`.
- The output is the same in each run: the own functions in the order of `go list`, then each function that is new.
- A function without a body, for example one in assembly or from `//go:linkname`, has no calls.

`go test` in `drivers/go` runs the tests. `described` writes the records as a short text. `testdata/workflowcheck` has the test data of
`workflowcheck`: a small judge in `workflowcheck_test.go` finds the bad functions from the records and compares the reasons.

## The rules for Go

`src/ir` reads the records. A wrong record is an error with the number of its line. `value.rs` has the sentence for each code of a value
that is not known. All rules are in `src/temporal/go`:

- `graph/value.rs`: an interface method becomes the list of its methods. An interface method of a closed package and a clean one stay
  as they are. An interface without a type is not known in own code. In a module such a call cannot occur, so it is clean.
- `graph/returned.rs`: a result becomes all functions that the called function returns there. A result of a closed package is clean, for
  example `cancel` from `workflow.WithCancel(ctx)`. A returned parameter is not known.
- `graph/calls.rs`: a call in a closed package, in a clean function or below `//workflowcheck:ignore` has no row. In the standard
  library, a call with more than one target or with an unknown target has no row, because a user cannot do anything with it.
- A function that the code puts into a field, a list, a map or a channel has no row. The call that takes it from there is not known, so
  the line is undecided at the call. A field of the SDK is different: the SDK runs the function, for example the `Validator` of
  `workflow.UpdateHandlerOptions`, so the row is a call.
- `graph/library.rs`: a construct and a function with the kind `random order` or `the Go scheduler` is red only in own code. In a module
  it is not known, and in the standard library it has no row. Of 77 workflows that `workflowcheck` makes bad, 55 are correct, and the
  usual reason is such a line in `encoding/json`, `reflect` or a template. The result of these packages does not depend on it.
- Each function of a package that Go does not compile has a row that is not known, because some of its calls can be absent.
- `graph/given.rs`: a closed or clean function calls the functions that it gets, except those in `does_not_run`.
- `driver` puts the text of the driver into the program `twa`, builds it with the Go of the project and starts it. The finished driver
  is in the build cache of Go (`go env GOCACHE`), in the folder `twa`. The version of Go and a hash of the text are its name. A new
  file of the driver needs a new name in `build.rs`.
- `roots.rs`: the roots are the own functions and methods whose first parameter is `workflow.Context`, also through an alias. The
  code does not tell which of them is registered as a workflow.

### The borders of Go

| Border | Reason |
|---|---|
| `go.temporal.io/sdk/...` without `contrib` is closed | The SDK uses goroutines and locks in a deterministic way. |
| `SideEffect`, `MutableSideEffect` do not run their function | The result goes into the history. |
| `ExecuteActivity`, `ExecuteLocalActivity`, `ExecuteChildWorkflow`, `SignalWithStartWorkflow`, `NewContinueAsNewError` do not run their function | It runs in a different place, or it is a workflow and a root. |

`clean.rs` has the functions that are infected in their code and clean in their result:

| Functions | Reason |
|---|---|
| `(error).Error`, `(fmt.Stringer).String` | They have hundreds of methods, and they make a text. |
| `slices.Sorted`, `slices.SortedFunc`, `slices.SortedStableFunc` | They sort what they get, so `slices.Sorted(maps.Keys(m))` is green and `slices.Collect(maps.Keys(m))` is red. |
| `proto.Clone` of protobuf | It goes over a map, and the result is the same for each order. |
| `(*sync.Pool).pinSlow` | It asks for the number of processors to divide the memory. |

`fmt.Sprintf`, `json.Marshal` and templates have no row: their loops and locks are in the standard library. A new row needs a real
project with a different colour or many more undecided lines without it.

The table in `src/temporal/go/infected` starts with the names of `workflowcheck` of the Go SDK: `time.Now`, `time.Sleep`,
`math/rand.globalRand`, `crypto/rand.Reader`, `os.Stdin`, `os.Stdout`, `os.Stderr`. These are the additions:

| Additions | Reason |
|---|---|
| `math/rand/v2` | Its random numbers come from the runtime, not from `globalRand` of `math/rand`. |
| `github.com/google/uuid` | Its reader is a variable of its own. The package is a dependency of the SDK. |
| `maphash.String`, `maphash.Bytes`, ... | Each process has a different seed, and a seed cannot go into the history. |
| `runtime.NumCPU`, `runtime.GOMAXPROCS`, `(time.Time).Local` | The answer depends on the host. |
| `os.Getenv`, `os.ReadFile`, `time.After`, ... | They go to the runtime or to the system, and `workflowcheck` says nothing. |
| `net/http.Get`, `(*database/sql.DB).QueryContext`, `(*os/exec.Cmd).Run`, `log.Println`, ... | Some of them are infected only through a goroutine in the standard library, and others through `time.Now`. The table gives them the correct kind. |
| `(*errgroup.Group).Go` of `golang.org/x/sync` | A package that is a dependency of the SDK, and its duty is to start a goroutine. |
| `(*sync.WaitGroup).Go`, `(*sync.Map).Range`, `(reflect.Value).MapRange`, `json/v2.Marshal`, ... | The construct is inside the standard library, so only the table tells it. |
| The closures in `maps.Keys`, `maps.Values`, `maps.All` | `maps.Keys(m)` does nothing. The loop over its result has a random order. |
| `client`, `activity` and `worker` of the SDK | They are closed, and a workflow must not use them. |

The name of a function is the name that `types.Func.FullName()` gives. To add a function, add its name to the row of its package or type:

```rust
("database/sql.Stmt", row("Exec* Query*")),
```

A test makes sure that no name has two rows and that no infected function is clean.

## Infected functions

Static state is infected without a table. The table for PHP is in `src/temporal/infected`, one file for each different kind. To add a function, add its name to a row:

```rust
row("date gmdate idate").clean_with(Argument(1)),
```

`clean_with` tells when a call of the function is clean:

| Rule | Clean call |
|---|---|
| `Argument(1)` | The argument at position 1 is there: `date('Y', $timestamp)` |
| `Date(0)` | The argument at position 0 is there and can be a date: `$date->diffInDays($other)`, not `diffForHumans(['parts' => 2])` |
| `AbsoluteText` | The text of the date does not need the clock: `new DateTime('2026-10-01')` |
| `CompleteFormat` | The format gives the date and the time: `createFromFormat('!Y-m-d', $text)` |
| `NotKnown(reason)` | No call. Each call is undecided. |

A test makes sure that each name exists in PHP and that no name is there two times.

`carbon.rs` is the table of Carbon 2 and 3. A row has the names of the methods without a class, because `Carbon`,
`CarbonImmutable`, `Factory` and the traits have the same methods. A method that is not in the table is clean. No test compares
these names with Carbon: when you change the table, read the source of Carbon.

`uuid.rs` is the table of Ramsey UUID 4 and of `Temporal\Common\Uuid`. A function that makes a new identifier is infected, and also
the generators and the providers that it uses. `fromDateTime()` is clean only with a node and a clock sequence. No test compares the
names with Ramsey UUID.

`client.rs` is the table of the client of the SDK. A function that connects, sends, or makes a stub of a workflow is infected. A
test reads the public functions of the clients in `src/Client`: a new function must go into the table or into the list of the clean
functions in the test.

`replay.rs` has the functions of the SDK that tell if the workflow runs again from its history. Each call is undecided. The property
`$isReplaying` of the inputs of an interceptor is not a call, so `twa` does not find it.

## Model

The input is a `Workflow` from `tree.rs`: the steps of the workflow and of its handlers. Each step has a `Place`, a number that the
model gives back and does not read. `Checker::answers` gives an answer to three questions:

| Question | Error |
|---|---|
| `lost_operation` | The workflow completes, and an activity or a child workflow that nobody waits for is open. |
| `running_handler` | The workflow completes or fails, and a handler still runs. |
| `cancelled_cleanup` | A cleanup cannot start its activity, because the scope is cancelled. |

An answer is "none", "possible" or "certain", or "too large" when the search finds more than `Checker::largest` states. "Too large"
is not "none". A possible and a certain answer have the path: the shortest list of places and events that ends with the error.

- `Workflow.tla` has the rules of the SDK. It is the same for each workflow. The crate `everystate` examines all orders of the
  events: an operation ends, a handler starts, a client cancels the workflow.
- `code` makes the steps from the tree. An error, `return`, `break` and `goto` go through `finally`, so the code of `catch` and
  `finally` has one copy for each kind of error. A handler has one task for each message that can come at the same time.
- `table` writes the steps as TLA+. It removes the steps, the names, the keys and the operations that cannot change an answer.
- `run` starts the search. `everystate` permits one search in a process, so the program starts itself with the hidden argument
  `--check-one-model`. `everystate` reads its modules only from files, so there is a temporary folder.
- `path` changes the states of `everystate` into events.

The first search has no names: a condition can have each answer at any time. An error of this search is possible. The second search
looks only for these errors. In it, a condition gives its answer one time, and the path does not use a name again that a step
changed or a condition read. An error of this search is certain: the path makes no guess about a value.

The second search has these rules too:

- `Learn` gives a name a new value from outside, for example the result of an activity. The next condition can have each answer.
- A wait for a condition ends after the only write of its names, or after a `Learn`. With no write or with writes in two places, the
  wait ends only in the first search. A wait with a timer ends always.
- A choice is no guess when each of its ways comes to the same step. `table/silent.rs` finds these choices.
- A handler that waits for a condition is not certain to run when it can end directly after this wait: the condition can be true at
  once.

An operation has a class of errors, because `catch (ActivityFailure)` does not take the error of a child workflow. The classes are
numbers. `tree.rs` has three modes of a wait: for all, for the first success (`Promise::any`), for the first end (`Promise::race`).

- A scope runs until its first wait before the code after it continues. No other step runs between two waits, so the model does not
  look for more orders there.
- A race for the first success has its own error when no operation succeeds, also after a cancel. A race can have no operations,
  because the code gives a value or an empty list to it. Then the first search looks at the value and at the error, and the second
  search stops.
- A cancelled scope runs after the end of the workflow, because its activities are cancelled before the workflow closes.
- The SDK gets the events of one workflow task together: signals and cancels, then results, then updates. It reads all of them before
  the code continues. So a handler starts, or a cancel comes, after a wait is over and before the next step. A result comes after the
  cancel of its operation. While the SDK has no command to send, the code continues at once. `batch` in `Workflow.tla` has this state.
- In the second search, a signal handler continues before the other code. When the order of two steps is not known, the path stops.
- `WaitForUnknown` ends at any time in the first search and never in the second one. When the workflow can come to it, a lost
  operation is never certain.
- The scope of `then()` is a reaction. It waits for an operation, but an operation is lost when only such a scope waits for it and
  nobody waits for the scope.
- One `ScopeId` has one task. When a loop starts a scope that still runs, the model ignores the second start.
- After `Workflow::async()`, the SDK gives the calls of the outer code to the new scope until the next wait. A cancel of the scope
  cancels them too. The model does not have this rule.
- A cancel in the same workflow task as the end or as `continueAsNew` removes the command that ends the run. The model does not have
  this rule.
- The model has one state for all starts of one operation. When a different task starts it again, a wait covers both.
- `Promise::race` without operations never ends. In the first search the code after it continues.
- The flag `propagateCancellationToNewScopes` is off.
- When you make the model smaller, compare its answers with the answers of the larger one on many random trees.

## Steps

`src/temporal/steps` walks through the trees of a workflow and writes the steps of the model:

- `workflow.rs`: one model for one workflow method, with the constructor before it and one message for each signal and update handler.
- `reach.rs`: a function is in the model when it reaches a step of the SDK. It is the spread of `src/graph` with other sources. A
  function that reaches no step gives only the names that it reads and writes.
- `meaning.rs`, `stubs.rs`: the tables of the SDK. To add a function of `Temporal\Workflow`, read its source and add it to a row or to
  `NO_STEP`. A test compares the names with the SDK.
- `link.rs`, `memory.rs`: a link is what a name can hold: an operation, a scope, a function, a stub, an object. A name holds all links
  that the code puts into it, in no order. The walk starts again until no name gets a new link.
- `frame.rs`: each call of a function has its own local names. A property belongs to its object. All objects of one class are one
  object.
- `calls.rs`, `sdk_calls.rs`, `objects.rs`: what a call does. An own function goes inline, and `yield` of a generator makes a scope.
- `waits.rs`: what `yield` waits for. `choices.rs`, `statements.rs`: the control flow.
- `errors.rs`: which `catch` takes which class. Two classes that each `catch` of the workflow handles equally are one number.

A place that the walk does not understand becomes `WaitForUnknown` and a reason in the report. Never return an empty block for it: a
missing step can make a wrong green. When one of several ways runs, `one_of` writes a name and reads it, so the way is never certain.

## Tests

```bash
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
cd drivers/go && GOWORK=off go test .
```

| File | Tests |
|---|---|
| `tests/graph.rs`, `tests/undecided.rs` | The graph without PHP |
| `tests/php` | One test for each form of a call |
| `tests/flow` | One tree for each construct. `text.rs` writes a tree as a text. |
| `tests/workflows` | Small projects, the whole output of the program |
| `tests/workflows/orders` | Small workflows with the source of the SDK, the answers of `twa model` |
| `tests/infected.rs` | The table of infected functions |
| `drivers/go/*_test.go` | The records of the Go driver |
| `tests/ir.rs` | One record of each kind, and the errors |
| `tests/go_rules` | The rules for Go, with records that are written by hand |
| `tests/go_projects` | Small Go projects, the whole output of the program. These tests need the command `go` |
| `tests/model` | The model: the answers and the paths of 15 workflows, and one test for each kind of step |

Write the test first. Give each new form of a call one red and one green function.
