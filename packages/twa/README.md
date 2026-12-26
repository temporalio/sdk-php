# twa: Temporal Workflow Analyzer

`twa` finds nondeterministic code in PHP workflows. It reads the source of a project and its `vendor` folder. It never runs PHP.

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

## Limits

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
