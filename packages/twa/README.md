# twa: Temporal Workflow Analyzer

`twa` finds nondeterministic code in PHP and Go workflows. It reads the source of a project and of its packages. It never runs the code
of the project. The examples are in PHP, and [Go](#go) has its own section.

A workflow runs again from its history. When its code reads the clock, a random number or a configuration, the second run can take
a different way, and the workflow fails. `twa` finds such a call also when it is ten functions below the workflow.

## Install

You need Rust 1.100 or later.

```bash
cargo install --path packages/twa
```

Install the packages of your project first (`composer install`). A call into a package that is absent cannot be examined.

## Use

```bash
twa <project folder>
```

Example. This workflow takes a random subject:

```php
#[WorkflowInterface]
final class NewsletterWorkflow
{
    private $mailer;

    public function __construct()
    {
        $this->mailer = Workflow::newActivityStub(
            Mailer::class,
            ActivityOptions::new()->withStartToCloseTimeout(60),
        );
    }

    #[WorkflowMethod]
    public function send(string $list)
    {
        $subject = (new Subjects())->pick();
        yield $this->mailer->send($list, $subject);
    }
}
```

```
App\NewsletterWorkflow::send is red
    src/Subjects.php:13 return self::ALL[array_rand(self::ALL)];
        in function App\Subjects::pick
        calls array_rand
            array_rand (random numbers)
        src/NewsletterWorkflow.php:28 calls App\Subjects::pick
    and has undecided lines
    src/NewsletterWorkflow.php:29 yield $this->mailer->send($list, $subject);
        calls mixed::send
            the type is mixed

Workflows: 1. Root functions: 1 red, 0 undecided, 1 green. Undecided lines: 1 new, 0 trusted. Red lines: 1 new, 0 trusted. Outdated entries: 0.
```

A red line is the last line of your code before the infected function: it calls the infected function, reads static state, or calls a
package. The report shows each red line of a method, with its function, its call and the targets of the call. Then it shows the path
from the method to the line: the workflow calls `pick`. When the target is in a package, the steps in the package come next.

The correction: `$subject = yield Workflow::sideEffect(static fn(): string => (new Subjects())->pick());`

The report tells each fact one time:

- Lines with the same call, the same targets and the same path come together and have one description.
- A line that a second method also reaches has its description in the first method. The second method shows the line and the name of
  the first method. For a red line it also shows the path to the line.
- The steps in a package are shown the first time, and the path to a function one time in a method. Later, `as above to is_file (files)`
  replaces the steps: the same steps are above, and they end at `is_file`.

```
App\NewsletterWorkflow::preview is red
    1 red line, described in App\NewsletterWorkflow::send
        src/Subjects.php:13 return self::ALL[array_rand(self::ALL)];
        src/NewsletterWorkflow.php:35 calls App\Subjects::pick
```

## Colours

The root functions are the constructor and the workflow, signal, query and update methods of each workflow class.

| Colour | Meaning | What to do |
|---|---|---|
| Red | Each possible target of the call reaches an infected function. | Correct the code. |
| Undecided | Some targets are infected and others are not, or the target is not known. | Read the line. Add a type, or trust the line. |
| Green | No call reaches an infected function. | Nothing. |

Infected functions are the built-in functions of PHP that read or change something outside of the workflow: time, random numbers,
identifiers, the host, files, the network, databases, processes, waiting, shared state of the process, and output.

A function of your project that reads changeable static state is infected too:

```
    src/Registry.php:17 return self::$items[$id] ?? null;
        in function App\Registry::get
        calls App\Registry::$items
            App\Registry::$items (static state)
        src/NewsletterWorkflow.php:28 calls App\Registry::get
```

One PHP process runs all workflows of a worker. A static property keeps the values of other workflows, and a new process starts
without them.

| Code | Colour of the function |
|---|---|
| Reads `self::$items`, and your code writes this property in any place | Red |
| Reads `$count` after `static $count = 0;`, and the same function writes it | Red |
| Only writes `self::$items` | Green |
| Reads a static property that nobody writes | Green |
| Reads a static property of a package, for example `FeatureFlags::$x` | Green |

The functions of Carbon that read the clock are infected too. Carbon is a dependency of the SDK, so `twa` has a table for it and
does not examine its code. The class of your project that extends `Carbon` has the same table.

| Call | Colour |
|---|---|
| `Carbon::now()`, `$date->isPast()`, `$date->diffInDays()`, `Carbon::parse('tomorrow')` | Red |
| `$date->diffInDays($other)`, `Carbon::parse('2026-10-01')`, `CarbonInterval::seconds(5)` | Green |
| `Carbon::parse($text)`, a macro | Undecided |

A new identifier of Ramsey UUID is infected, also when you give a date to `uuid7()`: the other bytes are random. `Uuid::v4()` of the
SDK is infected too. Use `Workflow::uuid7()`.

| Call | Colour |
|---|---|
| `Uuid::uuid1()`, `Uuid::uuid4()`, `Uuid::uuid7($date)`, `Uuid::getFactory()->uuid4()` | Red |
| `Uuid::uuid5($namespace, $name)`, `Uuid::fromString($text)`, `$id->toString()` | Green |

The client of the SDK sends requests to the server, so it is infected in a workflow: `WorkflowClient::start()`,
`WorkflowClient::newWorkflowStub()`, `ScheduleHandle::trigger()`. Use `Workflow::newChildWorkflowStub()` or an activity.

`Workflow::isReplaying()` is undecided, because its answer is different in a replay. A log below `if (!Workflow::isReplaying())` is
correct, and an activity there is an error. `twa` does not follow the branch, so read the line.

PHP runs some functions without a call in the source. `twa` follows them as calls:

| Code | Function |
|---|---|
| `"$id"`, `'order-' . $id`, `(string) $id`, `implode(',', [$id])` | `__toString()` |
| `foreach ($items as $item)`, `yield from $items`, `[...$items]`, `iterator_to_array($items)` | `getIterator()`, or the methods of `Iterator` |
| `$bag['key']`, `isset($bag['key'])`, `$bag[] = $item`, `unset($bag['key'])` | `offsetGet()` and the other methods of `ArrayAccess` |
| `$row->name`, when the class has no visible property with this name | `__get()`, `__set()`, `__isset()`, `__unset()` |
| `$row->name`, when the property has a hook | the hook |
| `count($bag)`, `json_encode($view)`, `serialize($state)`, `clone $order` | `count()`, `jsonSerialize()`, `__serialize()`, `__clone()` |

PHP runs the default value of a parameter only when the call does not give the argument. So the colour depends on the call:

```php
public function __construct(public string $text, public \DateTimeImmutable $at = new \DateTimeImmutable()) {}
```

| Call | Colour |
|---|---|
| `new Letter('')` | Red |
| `new Letter('', $at)`, `new Letter('', at: $at)` | Green |
| `new Letter(...$arguments)`, `array_map($this->show(...), $items)` when `show()` has such a parameter | Undecided |

A root function with such a parameter is red, because the input of the workflow can have fewer arguments.

The infection stops at these places:

- a call of an activity or of a different workflow through its stub
- the function in `Workflow::sideEffect()`
- the other functions of the SDK, of Carbon, of Ramsey UUID and of `React\Promise`, but a function that you give to them is called:
  `Promise::map($items, fn($item) => uniqid($item))` is red
- the logger in `Workflow::getLogger()->info()`. A logger in a variable or in a property is examined

## Baseline

The baseline is a list of the undecided lines that you trust.

1. Run `twa <project folder>` and read each undecided line.
2. Run `twa <project folder> --generate-baseline`. It writes `twa-baseline.toml` into the project folder.
3. Commit the file.

```toml
[[trusted]]
file = "src/NewsletterWorkflow.php"
function = 'App\NewsletterWorkflow::send'
line = "yield $this->mailer->send($list, $subject);"
calls = "mixed::send"
possible = ["the type is mixed"]
count = 1
```

The next runs read the file:

| What changed | Answer |
|---|---|
| Nothing, or the line moved | Silent |
| The text of the line | The entry is outdated, and the line is new |
| The call has one more infected target | The line is new |
| The call is green now | The entry is outdated |
| The call is red now | An error with the path |

An outdated entry is a message, not an error. In the example, the type `private Mailer $mailer;` makes the line green:

```
twa-baseline.toml has an outdated entry: src/NewsletterWorkflow.php App\NewsletterWorkflow::send
    yield $this->mailer->send($list, $subject);
        calls mixed::send
        count 1, now 0
```

### A red line that is not a problem

Red means that the call is in the code. It does not mean that the line runs. Here the workflow always gives a clock:

```php
$now = $this->clock !== null ? ($this->clock)() : time();
```

```
App\NewsletterWorkflow::send is red
    src/Deadline.php:13 $now = $this->clock !== null ? ($this->clock)() : time();
        in function App\Deadline::isReached
        calls time
            time (time)
        src/NewsletterWorkflow.php:29 calls App\Deadline::isReached
    and has undecided lines
    src/Deadline.php:13 $now = $this->clock !== null ? ($this->clock)() : time();
        calls $this->clock
            the called value is not known
```

`--generate-baseline` never writes a red line. Write an entry for each red line by hand. The report has all values in the description of
the line:

| Value | Text in the report |
|---|---|
| `file` and `line` | The place and the code of the red line: the file is before the line number, and the code is after it |
| `function` | The text after `in function`. Without this text, the method that `is red` |
| `calls` | The text after `calls` |
| `red` | Each line below `calls`, without the kind in brackets |
| `count` | The number after `count`. Without this text, 1. Equal code in two lines of one function is one entry: add the numbers |

```toml
[[trusted]]
file = "src/Deadline.php"
function = 'App\Deadline::isReached'
line = "$now = $this->clock !== null ? ($this->clock)() : time();"
calls = "time"
red = ["time"]
count = 1
```

Use single quotes for a value with `\` or `"`, and `'''` for a value with both kinds of quotes. When `calls` or `red` is wrong, the next
run tells the correct value.

The same line also calls `$this->clock`, and its target is not known. `--generate-baseline` adds an entry for it and keeps your
`red` entry.

## Continuous integration

The exit code is `1` when a root function is red or when an undecided line is not in the baseline. Otherwise it is `0`.

## The order of events

```bash
twa model <project folder>
```

A workflow can be correct in each step and wrong in one order of events: an activity fails while an update handler runs, or a client
cancels the workflow before its cleanup. `twa model` looks at all orders for each workflow and answers three questions:

| Red when | Correction |
|---|---|
| The workflow completes or continues as new while an activity, a child workflow or a Nexus operation runs, and no code waits for it | `yield` the promise, or put it into `Promise::all()` |
| The workflow ends while a signal or an update handler runs | `yield Workflow::await(fn() => Workflow::allHandlersFinished())` on each way to the end, also after an error |
| The code of a `catch` or a `finally` starts an activity after a cancel. The SDK refuses it, because the scope is cancelled | Start it in `Workflow::asyncDetached()` |

Example. This workflow closes the desk after each review:

```php
#[WorkflowInterface]
final class ReviewWorkflow
{
    private $desk;

    public function __construct()
    {
        $this->desk = Workflow::newActivityStub(
            Desk::class,
            ActivityOptions::new()->withStartToCloseTimeout(60),
        );
    }

    #[WorkflowMethod]
    public function review(string $text)
    {
        try {
            yield $this->desk->inspect($text);
        } finally {
            yield $this->desk->close();
        }
    }

    #[UpdateMethod]
    public function accept(string $name)
    {
        yield $this->desk->tell($name);
    }
}
```

```
App\ReviewWorkflow::review is red
    the workflow ends while the update handler accept still runs
        1. src/ReviewWorkflow.php:26 starts inspect
               yield $this->desk->inspect($text);
        2. src/ReviewWorkflow.php:26 inspect fails
        3. src/ReviewWorkflow.php:28 starts close
               yield $this->desk->close();
        4. src/ReviewWorkflow.php:33 the update accept comes
               public function accept(string $name)
        5. src/ReviewWorkflow.php:35 starts tell
               yield $this->desk->tell($name);
        6. src/ReviewWorkflow.php:28 close fails
               yield $this->desk->close();
        7. src/ReviewWorkflow.php:28 the workflow fails with this error
        8. src/ReviewWorkflow.php:35 the update handler accept still runs
               yield $this->desk->tell($name);
    the cleanup after a cancel cannot start, because its scope is cancelled
        1. src/ReviewWorkflow.php:26 starts inspect
               yield $this->desk->inspect($text);
        2. src/ReviewWorkflow.php:26 the workflow is cancelled
        3. src/ReviewWorkflow.php:28 cannot start close: the scope is cancelled
               yield $this->desk->close();

Workflows: 1. 1 red, 0 undecided, 0 green.
```

Each error is one sentence and the shortest order of events that ends with it. Read the events from the first to the last. A line with
code belongs to each event with the same place. This `finally` makes the workflow green:

```php
yield Workflow::asyncDetached(function () {
    try {
        yield $this->desk->close();
    } finally {
        yield Workflow::await(fn() => Workflow::allHandlersFinished());
    }
});
```

| Colour | Meaning |
|---|---|
| Red | The order of events can occur, and it needs no guess about a value. |
| Undecided | `maybe`: the order needs a value that `twa` does not know, for example the answer of an `if` after the code wrote its name. Or `twa` does not know a step, and it shows the line with the reason. Or the workflow has too many orders of events. |
| Green | No order of events gives one of the three errors. |

The exit code is `0` only when each workflow is green. The baseline has no effect on this command.

What it does not find:

- An error that needs two messages of one handler. Each handler gets one message.
- A scope that nobody waits for: in `Workflow::async(function () { yield $this->desk->close(); });` the scope waits for its activity.
- An activity that starts directly after `Workflow::async()`. The SDK gives it to the new scope until the next `yield`, so a cancel of
  the scope cancels it too.
- An activity that one place in the code starts in two scopes. A wait for the first start covers the second one.
- A handler that the code registers with `Workflow::registerSignal()`. When it has steps, the workflow is undecided.
- `Workflow::await()` without `yield`, a wait that never ends, and an error in the values.
- A race of scopes, `Promise::some()`, `await()` with a condition and a promise, and a function that calls itself are not in the model.
  The workflow is undecided.

## Go

`twa <project folder>` reads the folder as a Go project when it has a `go.mod` or a `go.work` file and no `composer.json`. The colours,
the report, the baseline and the exit code are the same as for PHP. `twa model` reads only PHP projects.

You need the Go of the project and its packages (`go mod download`). The first run builds a small program with this Go and keeps it in
the build cache of Go. The program reads the project with the types of the Go compiler. It never runs the code of the project.

Example. This workflow takes a random subject:

```go
func Newsletter(ctx workflow.Context, list string) error {
	options := workflow.ActivityOptions{StartToCloseTimeout: time.Minute}
	ctx = workflow.WithActivityOptions(ctx, options)
	subject := PickSubject()
	return workflow.ExecuteActivity(ctx, Send, list, subject).Get(ctx, nil)
}
```

```
example.com/news/app.Newsletter is red
    app/subjects.go:8 return subjects[rand.Intn(len(subjects))]
        in function example.com/news/app.PickSubject
        calls math/rand.Intn
            math/rand.Intn
        app/newsletter.go:12 calls example.com/news/app.PickSubject
        app/subjects.go:8 calls math/rand.Intn
        math/rand/rand.go:464 calls math/rand.globalRand (random numbers)

Workflows: 1. Root functions: 1 red, 0 undecided, 0 green. Undecided lines: 0 new, 0 trusted. Red lines: 1 new, 0 trusted. Outdated entries: 0.
```

The correction:

```go
var subject string
pick := func(ctx workflow.Context) any { return PickSubject() }
if err := workflow.SideEffect(ctx, pick).Get(&subject); err != nil {
	return err
}
```

The root functions are the functions and the methods of the project whose first parameter is `workflow.Context`. A helper with this
parameter has its own answer.

| Red code | In the report | Use |
|---|---|---|
| `go f()`, `<-ch`, `ch <- x`, `range ch` | the Go scheduler | `workflow.Go()`, `workflow.NewChannel()`, `workflow.NewSelector()` |
| `range` over a map, `slices.Collect(maps.Keys(m))` | random order | `workflow.DeterministicKeys(m)`, `slices.Sorted(maps.Keys(m))` |
| `time.Now()`, `time.After(d)` | time | `workflow.Now(ctx)`, `workflow.NewTimer(ctx, d)` |
| `time.Sleep(d)` | waiting | `workflow.Sleep(ctx, d)` |
| `rand.Intn(n)`, `uuid.New()` | random numbers, identifiers | `workflow.SideEffect()` |
| `log.Println()`, `fmt.Println()`, `os.Stdout` | output | `workflow.GetLogger(ctx)` |
| `os.Getenv()`, `os.ReadFile()`, `http.Get()`, `sql.Open()` | the host, files, the network, databases | an activity, or an argument of the workflow |
| `os.Exit()`, `(*exec.Cmd).Run()`, `os.Setenv()` | processes, shared state | an activity |
| `client.Client` of the SDK | the network | `workflow.ExecuteChildWorkflow()`, `workflow.SignalExternalWorkflow()` |
| The packages `activity` and `worker` of the SDK | not for workflows | the package `workflow` |

A call is red also when these functions are deep in a package, for example `time.Now()` in a logger. A goroutine, a channel and a `range`
over a map are different: they are red only in your code. In a package they are undecided, and in the standard library `twa` says
nothing.

| Call | Colour |
|---|---|
| `store.Load()`, when each type with this interface has an infected `Load()` | Red |
| `store.Load()`, when some types have an infected `Load()` and others do not | Undecided |
| `s.now()`, when `now` is a field with a function | Undecided |
| `queue.Send()`, when this package starts a goroutine | Undecided |
| `workflow.IsReplaying(ctx)` | Undecided |
| `workflow.Go(ctx, func(ctx workflow.Context) { time.Sleep(d) })` | Red |
| `err.Error()`, `fmt.Sprintf()`, `json.Marshal()`, `slices.Sorted(maps.Keys(m))` | Green |

The infection stops at these places:

- the activity in `workflow.ExecuteActivity()` and the workflow in `workflow.ExecuteChildWorkflow()`
- the function in `workflow.SideEffect()` and `workflow.MutableSideEffect()`
- the other functions of the SDK. A function that you give to them is called
- a line, a block or a function with the comment `//workflowcheck:ignore` above it or at its end. `workflowcheck` of the Go SDK has the
  same comment

What it does not find:

- A read of a package variable that your code changes, and the first value of a package variable, for example `var start = time.Now()`.
- A goroutine, a random order, and a call through an interface or a value inside the standard library.
- The method `String()` that `fmt.Sprintf()` calls, and the methods that `json.Marshal()` calls.
- The address of a pointer in the text of `fmt.Sprintf("%v", value)`.
- A query handler or an update validator that changes the state of the workflow, and a function in `workflow.SideEffect()` that
  writes into a variable of the workflow.
- Files for a different system or with a build tag, `_test.go` files, and files with `import "C"`.

A `range` over a map is red also when the code sorts the keys after it. Use `workflow.DeterministicKeys(m)`, or write the comment.

## Limits

These are the limits for PHP. The limits for Go are in [Go](#go).

- `twa` does not follow values. It does not know which branch runs, or which class a container gives.
- A property without a type is `mixed`. A call on it is undecided.
- A red line has one path, the shortest way. A different way can be the real reason.
- A property of Carbon that reads the clock, for example `$date->age`, is not in the table. `twa` does not find it.
- A static property that always gets the same value, for example `self::$map ??= self::build()`, is red. Use a constant, or trust
  the line with a `red` entry.
- `$class::$items` and `$$name` do not give a name. `twa` does not see a read or a write there.
- A value with the type `\Stringable`, `\Traversable`, `\ArrayAccess` or a different interface of PHP does not give a class. `twa` does
  not know which `__toString()` or `getIterator()` runs, and it says nothing. Use your own interface or a class as the type.
- `twa` does not follow `__destruct()`, an autoloader, and `print`, `exit`, `<` or `var_dump()` with an object.
- `.blade.php` files and packages that are symbolic links are not read.

`docs/development.md` tells how the tool works.
