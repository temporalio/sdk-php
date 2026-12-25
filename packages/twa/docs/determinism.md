# Determinism check

Workflow code must be deterministic. On replay it must make the same commands. The `lint` command finds the PHP constructs
that can break this rule:

```bash
twa lint tests/php 'App\Lint\DeepCallWorkflow'
```

The command prints a JSON list. It exits with `0` for an empty list and `1` for findings.
On an error it writes the text to stderr and exits with `2`.

Without a class, the command checks each workflow class of the project in one process:

```bash
twa lint tests/php
```

It checks the classes in name order. Each finding has the field `class`: the first class that reaches the construct.
A construct that a later class also reaches is not given again. For a class that the check cannot read,
the command writes the same error text as for that one class to stderr. Then the exit code is `2`.

```json
[
    {
        "construct": "date()",
        "reason": "wall clock",
        "file": "workflows/Lint/Tax.php",
        "line": 11,
        "column": 16,
        "start": 132,
        "end": 136,
        "chain": ["App\\Lint\\DeepCallWorkflow::run", "App\\Lint\\Pricing::total", "App\\Lint\\Tax::rate"]
    }
]
```

`chain` is the path of calls from a handler of the workflow to the method that contains the construct.
A finding in the handler itself has a chain of one item. The check reports each construct once per file and line.
It gives one of the shortest chains from any handler. `file` is relative to the project directory.
`line` and `column` give the start of the construct. `start` and `end` are its byte offsets in the file.

The check starts at the constructor and at each method with `#[WorkflowMethod]`, `#[SignalMethod]`, `#[UpdateMethod]`,
`#[UpdateValidatorMethod]` or `#[QueryMethod]`. It follows the calls into the methods and functions of the project:
calls on `$this`, properties and parameters with a declared class, static calls, `new`, trait methods,
inline closures and arrow functions. It follows a method that a project class gets from a trait or a parent class in
`vendor`, for example `debug()` of `Psr\Log\LoggerTrait`. It follows a method on a new object, a local variable assigned from `new`
in the same method, or a typed arrow function parameter. Parentheses around the receiver do not change the call.
It follows `__invoke` for an object call, `__get` for a read of an absent property, and `__toString` for
a string cast, concatenation, interpolation or output.
The check follows trait aliases, `insteadof` rules, and static and instance calls on project enums.
It resolves class names and callables from literals, class constants, constant array entries and string concatenation.
For dynamic method calls it also checks enum backing values and resolves `static::` constants on the receiver class.
If the method name is unknown and the receiver class is known, it checks every method of the class.
It examines a parameter default when a call omits that argument. It checks the defaults of entry points.
When code accesses a property, the check examines its hooks. The chain names the property, for example `App\Order::$stamp`.
The check uses the class that declares the method for `self::` and private calls on `$this`.
In a trait, `parent::` uses the parent of the class that uses the trait.
The check also examines workflows that the converter refuses.

| Reason | Constructs |
|---|---|
| Replay can change the workflow result or its actions. | `Workflow::isReplaying()` selects a branch that sends a request, yields a promise, writes a property, returns or throws. The value is an argument, a property, a result or the condition of a loop. |
| The SDK cannot bind a method of another object or of a parent class to the workflow, so each message fails. | `Workflow::registerSignal()`, `registerUpdate()` and `registerQuery()` with a method that the class of the workflow does not declare, also for the validator. A dynamic handler has no finding, because the SDK calls it without a bind. |
| It stops the PHP process of the worker, so the workflow task fails each time and the workflow does not go on. | `exit` and `die` |
| `random value` | PHP random functions, random engines without a seed, `password_hash`, `uniqid`, Sodium and OpenSSL random generation, UUID and ULID generators |
| `wall clock`, `blocking sleep` | Current time, dates without fixed input, partial date formats, Carbon makers, `IntlCalendar` and PHP sleep functions |
| `process`, `environment`, `shared state` | Process control, POSIX calls, worker memory, resource usage, host information, environment variables, locale and configuration |
| `input or output` | Files, directories, streams, file metadata, file hashes, temporary files, database connections and writes to standard streams |
| `network` | cURL, sockets, DNS, host lookup, HTTP headers and mail |
| `output` | `echo`, `print`, `printf`, `vprintf`, `print_r` and `var_export` with a missing or false second argument, `var_dump`, `error_log` |
| `shared state` | `gc_collect_cycles`, `gc_enable`, `gc_disable`, a write to a static property, including a write through a local reference, a PHP function that changes this argument, for example `sort()` or `preg_match()`, array destructuring and `unset` on an element, a `static` variable, a `global` statement, `$GLOBALS`, `ini_set`, `date_default_timezone_set` |
| `object identity` | `spl_object_id`, `spl_object_hash` |
| `dropped promise` | A call of an activity stub or a child workflow stub, `Workflow::await()`, `awaitWithTimeout()`, `timer()`, `executeActivity()` and `executeChildWorkflow()` whose promise no code reads |

### Data of a message that the workflow erases

`lint` also finds a write that erases the data of a signal or an update before the workflow reads it. The reason is
`This write erases the data of a signal or an update that arrived before the wait.`

```php
yield $this->mail->ask($person);
$this->answer = null;
yield Workflow::await(fn(): bool => $this->answer !== null);
```

An answer that arrives while `ask` runs is lost, and the workflow waits for ever. Put the write before the `yield` that asks.

- The check starts at the workflow method and follows the methods of the class. It reports the write of a constant or an
  empty array to a property of `$this` when all of these are true: a signal method or an update method also writes the
  property, no code read the property after the last `yield`, and the next `yield` waits for the property with
  `Workflow::await()` or `Workflow::awaitWithTimeout()`.
- It gives no finding when each write of the message methods puts the same constant into the property, for example `true`.
- It gives no finding when the message methods read a different property that the workflow writes after the last `yield`,
  because such a property can close the workflow for messages during that `yield`.
- It does not examine a class that the converter cannot read.

### Data that the workflow reads before a lock

`lint` finds a value or a condition that the code computes before a lock and that the locked code makes old. The reason is
`The code reads the data before it gets the lock, and the locked code changes the data. A different call can change the data between.`

```php
$removed = $this->units - $units;
yield Workflow::runLocked($this->mutex, function () use ($removed, $units) {
    yield $this->payments->refund($removed);
    $this->units = $units;
});
```

Two updates that arrive together compute `$removed` from the same `$this->units`, and the second refund is too large.
Compute the value in the locked code.

- The check knows `Workflow::runLocked()` with a closure, and `$mutex->lock()` with an `$mutex->unlock()` after it.
- It reports a variable that the locked code uses, and a condition of an `if` that guards the lock, when they read data of `$this`
  that the locked code writes. A call of a method of the class that can throw is such a condition too. It follows the methods of the class and the variables that hold an object of `$this`.
- It gives no finding when the locked code reads the data again before the write, when the code writes the data between the
  read and the lock, or when no signal or update method can run the code or write the data.

### Values that continue-as-new drops

`lint` finds a value that the run changes in each round and gives to operations, and that the arguments of continue-as-new
do not contain. The reason is `The run changes this value and gives it to operations. The arguments of continue-as-new do not
contain it, so the next run starts again with the first value.`

```php
$this->labels++;
yield $this->shop->send("$depot-{$this->labels}");
if (Workflow::getInfo()->shouldContinueAsNew) {
    return yield Workflow::continueAsNew('Depot', [$depot]);
}
```

The next run uses the label `1` again. Give the value to the next run in the arguments of continue-as-new.

- The check knows `Workflow::continueAsNew()` and `Workflow::newContinueAsNewStub()` with the type of the same workflow.
- It examines the properties of `$this`, the parameters and the variables of the methods. It follows the calls of the methods of
  the class.
- It reports a value only when an operation gets it again after an earlier round changed it, and no code sets it to a constant
  between.
- It gives no finding for a value that ends the loop or the run, for example `if ($rounds > 100)`, and for a value that the code
  also sets from an operation or from a different value.
- It does not examine a value that only a result, a log or a timer uses.

### Keep replay deterministic

- Random values can change on replay, so use `Workflow::uuid()` for an ID or `Workflow::sideEffect()` to record a value.
- The host clock and delays differ on replay, so use `Workflow::now()` for time and `Workflow::timer()` for a delay.
- Worker state can change between tasks, so pass configuration as input or read host state in an activity.
- Local files and streams can change or receive duplicate writes, so access them in an activity.
- Network responses can change and replay can repeat a request, so send requests in an activity.

### Dropped promise

A call without `yield` starts the operation and goes on at once. The workflow does not see a failure of the operation, and
`Workflow::await()` does not stop the workflow. The check reports a call that is a full statement, and a promise in a
local variable or a list that no code of the method reads. Put `yield` before the call, or collect the promises and
yield `Promise::all()`.

- `Workflow::async()`, `Workflow::asyncDetached()` and `Workflow::continueAsNew()` are permitted. Use
  `Workflow::async()` for an operation that runs beside the workflow.
- An open timer has no effect after the end of the run, so `StandardNoOpenOperationAtTheEnd` permits it. Only this check
  reports a timer that no code waits for.
- The check does not find a promise that a second assignment to the same variable replaces.
- It does not find a promise that a method returns to a caller that ignores it.
- It assumes that a workflow method is a generator. A fork of the SDK where a call waits without `yield` gets findings
  that do not apply.

The check matches all global functions with the prefixes `posix_`, `pcntl_`, `memory_get_`, `file_`,
`curl_`, `socket_`, `stream_socket_`, `dns_` and `gethostby`.
It checks individual names in mixed families such as `fopen` and `fputs`, Sodium and OpenSSL.
It uses the resolved class name for library calls, including Carbon, Illuminate, Ramsey and Symfony.
A name-based UUID, a seeded engine and a hash of data already in memory do not require a random source.

- `strtotime` accepts a supplied non-null base timestamp. Without it, `strtotime`, date creation and Carbon parsing use
  the same date check.
  The format check accepts a complete timestamp, a Unix timestamp field, or a reset with `!` or `|`.
- The replay check follows local variables and project methods in conditions and branches.
  It reports the condition line. It checks `if`, ternary expressions, `match`, `&&` and `||`.
  Outside a condition it reports each use of the value: an argument, an assignment to a property or an array item, the
  result of the workflow or of a closure, a `switch` and the condition of a loop. It does not report an argument of the
  logger of `Workflow::getLogger()`, an argument of a built-in PHP function and an assignment to a local variable.
  Use `if (!Workflow::isReplaying())` for logging only. A call to `error_log` still has its own `output` finding.
- The date check gives a finding only when the date is sure to use the clock: no argument, `null`, or a constant text
  without a full date, for example `now`, `today`, `+1 day`, `12:30`, `25 December` or an empty text. A constant text
  with a full date gives no finding, for example `2024-01-01`, `1 March 2024` or `@0`. A text that the tool does not
  know gives no finding, because it is usually a date from the data of the run.
- The check follows static methods of project classes. It uses the static method names in the table only for external classes.
- The static calls on `Temporal\Workflow` are correct, for example `Workflow::now()` and `Workflow::uuid4()`.
- The check stops at `return` or `throw` in a block. It skips the body of `if (false)`.
  For constant subjects and conditions it follows the selected `match` arm or `switch` case.
  It uses the known enum case for `match ($this)` and checks integer arithmetic in nested conditions.
  It follows the next case if the selected case does not stop execution.
- The check skips a closure, arrow function or first-class function callable passed only to `Workflow::sideEffect()`.
  The callback can be inline, in a local variable or in a property of `$this`.
  When a helper returns a closure directly to `sideEffect`, the check examines the helper and skips the returned closure body.
  For a local closure that captures a variable by reference, the check uses the binding at the point of use.
  The check skips unused closures in local variables and properties of `$this`.
  It checks other argument expressions, for example `time()` in `Workflow::sideEffect($this->build(time()))`.
- The check follows constant string and array callables and first-class callables when code calls them.
  It reports a first-class function at its definition, for example `time(...)`. It skips unused first-class callables.
  It also follows the callbacks of the PHP functions that run the callback before they return, for example
  `array_map`, `usort`, `preg_replace_callback` and `call_user_func`. It does not follow the callback of
  `register_shutdown_function` or `set_error_handler`, which runs later.
- The function names follow the namespace rules of PHP. A function of the project with the same short name, for example
  `App\time()`, is not the built-in function. The check knows the functions in the files of the examined classes and in
  the `files` of the `autoload` and `autoload-dev` sections of `composer.json`.
- The check finds a class at its PSR-4 path or in a file that `classmap` or `files` of `composer.json` lists, or in a
  [file outside the autoload](usage.md#classes-outside-the-autoload), as `check` does.

The check does not see:

- the code of the vendor packages,
- a callable from runtime data when the receiver class is unknown,
- a method on a receiver whose class the check cannot find, such as an untyped property or a factory result.

The check uses local assignments in source order. It does not combine values from different branches.

The check examines the methods of an anonymous class as part of the method that contains the class.
Inside those methods, `$this` refers to the anonymous class.

## Mago

Mago 1.68 or later shows the findings of `lint` in `mago lint`.
Put this block into the `mago.toml` beside `composer.json`:

```toml
[source]
paths = ["src"]

[extension-hosts.twa]
command = ["twa", "mago-worker", "."]
workers = 1
```

- The worker checks the whole project once when it starts. Then it answers each file from that result.
  Each additional worker checks the whole project again, thus use `workers = 1`.
- Mago sends only the files of `[source] paths`. A finding in a different file is not shown.
  Add each PSR-4 root of `autoload` and `autoload-dev` in `composer.json` to `[source] paths`,
  for example `paths = ["src", "util-src"]`.
- The rule `twa/determinism` (error) gives the findings at the place of the construct.
  The rule `twa/unreadable` (warning) gives a workflow class that the check cannot read, at the class declaration.
  A workflow file with a syntax error gets this finding at the line of the error.
- Mago does not run `audit`. A model check takes seconds for each class. Run `audit` as a separate command.

Change the level of a rule or exclude files from it in `[linter.rules]`:

```toml
[linter.rules]
"twa/determinism" = { level = "warning", exclude = ["src/Legacy/**"] }
```
