# Rules

Workflow code must be deterministic. A replay runs the code again with the recorded history, and the code must send the
same commands. Each rule finds one kind of code that breaks this condition, or that uses the SDK incorrectly.

| Rule | Reason | Message |
|---|---|---|
| `undeclared-input` | undeclared input | The workflow method does not declare it, thus the SDK decodes it without a type. Declare the parameter in the workflow method too. |
| `clock` | wall clock | The time is different in a replay. Use Workflow::now(). |
| `blocking-sleep` | blocking sleep | It stops the worker process and all its workflows. Use yield Workflow::timer(). |
| `random` | random value | The value is different in a replay. Use Workflow::uuid7() or Workflow::sideEffect(). |
| `input` | input | The data can be different in a replay. Read it in an activity. |
| `native-loop` | native loop | It runs code at a time that the history does not contain. Use Workflow::timer(), Workflow::async() or a signal method. |
| `output` | output | Each replay does it again. Use an activity, or Workflow::getLogger() for a log. |
| `environment` | environment | The value can be different in another worker process. Read it in an activity. |
| `process-end` | end of the process | It stops the PHP process of the worker, so the workflow task fails each time and the workflow does not go on. Throw an ApplicationFailure to fail the workflow, or return to finish it. |
| `shared-state` | shared state | All workflows of the worker process use the same data, and a replay finds it changed. Keep the data in the workflow object. |
| `dropped-promise` | dropped promise | The workflow does not wait for it, so its error is lost and it can stop when the workflow ends. Use yield. |
| `unused-generator` | unused generator | The function has a yield, so this call only makes a generator and runs no line of the function. Write yield or yield from before it. |
| `replay` | replay | Replay can change the workflow result or its actions. |
| `lost-message` | lost message | This write erases the data of a signal or an update that arrived before the wait. |
| `stale-lock` | stale lock | The code reads the data before it gets the lock, and the locked code changes the data. A different call can change the data between. |
| `stale-error` | stale error | PHP keeps one last error for all workflows of the worker process, and a different workflow can change it before this read. Read it directly after the call that can fail, with no yield between. |
| `destructor` | destructor | PHP decides when the destructor of this object sends the command. Move the command to a method and call the method in the workflow. |
| `unbound-handler` | unbound handler | The SDK cannot bind a method of another object or of a parent class to the workflow, so each message fails. Give an arrow function, for example fn (string $x) => $this->saga->onCancel($x). |
| `side-effect-state` | state in a side effect | A replay does not run the closure, so this write does not occur again and the data is different. Return the value from the closure and write it after the yield. |
| `side-effect-command` | command in a side effect | The closure cannot send a command or wait: the SDK refuses it, and a replay does not run the closure. Call it in the workflow with yield. |
| `side-effect-failure` | failure in a side effect | The SDK records no result for a closure that throws, so the workflow task fails and the workflow cannot catch the error. Catch the error in the closure and return a value. |
| `version-not-awaited` | version with no yield | This code uses the promise and not the version, so the version has no effect. Write yield Workflow::getVersion(). |
| `query-state` | state in a query | A replay does not run a query, so the data of the workflow is different after it. Do not change data in a query. Use a signal or an update. |
| `validator-state` | state in a validator | A replay does not run a validator, so the data of the workflow is different after it. Write the data in the update handler. |
| `handler-command` | command in a query or a validator | A query and a validator cannot send a command or wait: the SDK refuses it, and a replay does not run them. Do it in a signal, in an update or in the workflow method. |
| `client-in-workflow` | client in a workflow | A client calls the server through the network: each replay does it again, and it stops the worker while it waits. Use an activity, a child workflow or Workflow::newExternalWorkflowStub(). |

## How the rules read the code

- The tool starts at the constructor, at each method with `#[WorkflowMethod]`, `#[SignalMethod]`, `#[UpdateMethod]`,
  `#[UpdateValidatorMethod]` or `#[QueryMethod]`, and at each handler that the code registers. It follows the values. Thus it
  knows a class name, a method name or a callable that comes from a variable, a property or an array. It reads only the
  code that a run can reach.
- It follows calls into the packages that the project calls. The place of such a finding is the call in the project, and the
  construct names both functions, for example `microtime() in tr()`.
- The closure of `Workflow::sideEffect()` is permitted code. It runs one time, and a replay reads its result. Only the rules
  `side-effect-state`, `side-effect-command` and `side-effect-failure` read the code in it.
- A replay does not run a query or the validator of an update. Thus a clock, a random value or the environment that only
  such a method reads is no finding. A write to the data of the workflow and a command there are findings.

## The rules

### undeclared-input

**What.** A parameter of a constructor with `#[WorkflowInit]` that the workflow method does not declare.

**Why.** The SDK takes the types of the input from the workflow method. It decodes the other parameters without a type.

**What to do.** Declare the parameter in the workflow method too.

### clock

**What.** The current time: `time()`, `date()` without a time, `new DateTimeImmutable()`, `Carbon::now()`, and a UUID or
ULID that contains the time. A date text without a full date also reads the clock, for example `+1 day` or `12:30`.

**Why.** A replay runs at a different time.

**What to do.** Use `Workflow::now()`. A date text that the tool does not know gives a possible finding. When each text of
your data has a full date, the code is correct.

### blocking-sleep

**What.** `sleep()`, `usleep()`, `time_nanosleep()` and `time_sleep_until()`. A query and a validator are not an exception.

**Why.** All workflows of a worker run in one PHP process. The call stops all of them.

**What to do.** Use `yield Workflow::timer()`.

### random

**What.** The random functions and engines of PHP, `uniqid()`, `password_hash()`, the keys of Sodium and OpenSSL, UUID and
ULID.

**Why.** A replay gets a different value.

**What to do.** Use `Workflow::uuid7()` for an identifier, or `Workflow::sideEffect()` to record a value.

### input

**What.** A read of a file, a folder, a stream, a socket, a database, cURL or DNS.

**Why.** The data can be different in a replay, and the read stops the worker while it waits.

**What to do.** Read the data in an activity.

### native-loop

**What.** An event loop, a signal or a tick of the process: `React\EventLoop\Loop`, `Revolt\EventLoop`, `Amp\async()`,
`Amp\delay()`, `pcntl_signal()`, `pcntl_alarm()`, `pcntl_async_signals()` and `register_tick_function()`. The package can be
absent. `new \Fiber` is a possible finding, because the code that resumes the fiber decides the order.

**Why.** The loop runs code at a time that the history does not contain. A replay runs it at a different time or not at all.

**What to do.** Use `Workflow::timer()` for a delay, `Workflow::async()` for code that runs beside the workflow, or a signal
method for a message.

### output

**What.** A write to a file or a process, `echo`, `print`, `var_dump()`, `error_log()`, `header()`, `mail()`, and a logger that
is not `Workflow::getLogger()`. A write that runs only when `Workflow::isReplaying()` is false is no finding. When the result of
such a write goes out of that code, the finding stays.

**Why.** Each replay does the write again.

**What to do.** Write in an activity. Use `Workflow::getLogger()` for a log.

### environment

**What.** Environment variables, `$_SERVER` and the other superglobals, `php.ini`, the process, the host, the memory, object
numbers, `config()`, and a static property that other code changes. The time zone and the locale of the process
are also environment. `Workflow::now()` gives a time in the zone of the process, thus its hour is a finding, and its timestamp
is not. The rule reports a read only when its value decides one of these:

- which commands the run sends,
- a part of a command that a replay compares, for example the name of an activity,
- which wait goes on.

The result of `spl_object_id()` and `spl_object_hash()` can be a safe array key, because a different number finds the same item.
Thus the finding is only possible when the number is an array key and nothing else. When the number goes to a comparison, a
calculation, a text or a sort by key, the finding is certain.

**Why.** Another worker process can have a different value. A replay does not compare the result of the workflow, the
arguments of an activity and the time of a timer. Thus a value that only gets there is no finding.

**What to do.** Read the value in an activity, or give it to the workflow as input. For a date, call `setTimezone()` with a
constant zone before `format()`.

### process-end

**What.** `exit` and `die`.

**Why.** The call stops the PHP process of the worker. The workflow task fails, and the server sends it again.

**What to do.** Throw an `ApplicationFailure` to fail the workflow. Use `return` to finish it.

### shared-state

**What.** A write to a static property, a `static` variable or a global variable, and a PHP function that changes the process,
for example `ini_set()`, `setlocale()` or `gc_collect_cycles()`.

A static property or a `static` variable that keeps one constant is no finding, for example
`self::$codes ??= array_flip(self::LIST)`. These conditions apply:

- Each write in the project gives the same value, and the code makes the value from constants only.
- The question "does it have the value" decides no command, no wait, no result and no other write.

**Why.** All workflows of the worker process use the same data. A replay in another process finds different data.

**What to do.** Keep the data in the workflow object.

### dropped-promise

**What.** An activity, a child workflow, a Nexus operation, a timer, an await, `Promise::all()` or a lock of a `Mutex` whose
promise no code reads. When a method returns such a promise and its caller does not use the result, the finding is at the
call that loses the promise, for example `$this->send();`. `Workflow::async()`, `Workflow::asyncDetached()` and
`Workflow::continueAsNew()` are permitted.

**Why.** A call without `yield` starts the operation and goes on at once. The workflow does not see a failure of the
operation, and `Workflow::await()` does not wait. After `$mutex->lock();` the code runs while another call holds the lock.

**What to do.** Put `yield` before the call, or collect the promises and yield `Promise::all()`. Use `Workflow::async()` for an
operation that runs beside the workflow.

### unused-generator

**What.** A call of a function with a `yield` whose generator no code uses, for example `$this->send();`. When a method returns
the generator and its caller does not use it, the finding is at the call that loses the generator. A generator that the code
keeps, gives to a function or iterates is no finding.

**Why.** PHP runs no line of such a function until code reads the generator. Thus the workflow does not start the activities
in it, and no error tells it.

**What to do.** Write `yield` or `yield from` before the call. Use `Workflow::async()` for code that runs beside the workflow.

### replay

**What.** `Workflow::isReplaying()` that decides a command, a wait, a write to a property, a result or an exception.

**Why.** The value is `false` in the first run and `true` in a replay. Thus the two runs are different.

**What to do.** Use `Workflow::isReplaying()` only for a log or a metric.

### lost-message

**What.** A write that erases the data of a signal or an update before the workflow reads it.

```php
yield $this->mail->ask($person);
$this->answer = null;
yield Workflow::await(fn(): bool => $this->answer !== null);
```

**Why.** An answer that arrives while `ask` runs is lost, and the workflow waits for ever.

**What to do.** Put the write before the `yield` that asks.

### stale-lock

**What.** A value or a condition that the code computes before a lock and that the locked code makes old.

```php
$left = $this->stock - $units;
yield Workflow::runLocked($this->mutex, function () use ($left) {
    yield $this->warehouse->reserve($left);
    $this->stock = $left;
});
```

**Why.** Two updates that arrive together compute `$left` from the same `$this->stock`, and one of the two changes is lost.

**What to do.** Compute the value in the locked code.

### stale-error

**What.** A read of the last error of PHP when the code can wait between the call that sets it and the read, or when no call sets
it. The readers are `json_last_error()`, `preg_last_error()`, their `_msg()` functions, `error_get_last()`,
`libxml_get_errors()`, `libxml_get_last_error()` and `DateTime::getLastErrors()`.

```php
$rows = json_decode($body, true);
yield $this->archive->save($body);
if (json_last_error() !== JSON_ERROR_NONE) {
    yield $this->archive->reject($body);
}
```

**Why.** The PHP process has one last error. While this workflow waits, a different workflow can call `json_decode()`. A replay
does not run that workflow, so it finds a different error. A `json_decode()` with `JSON_THROW_ON_ERROR` does not change the last
error. A correct call does not erase the errors of `error_get_last()` and `libxml_get_errors()`. Only `error_clear_last()` and
`libxml_clear_errors()` erase them.

**What to do.** Put the read directly after the call, before the `yield`, or use `JSON_THROW_ON_ERROR`.

### destructor

**What.** An object whose destructor sends a command or waits. The place is the line that makes the object, and the chain goes
to the command.

**Why.** PHP calls the destructor when no code holds the object, or when it collects cycles. A replay can call it at a
different time.

**What to do.** Move the command to a method, and call the method in the workflow.

### unbound-handler

**What.** A handler for `Workflow::registerSignal()`, `Workflow::registerUpdate()` or `Workflow::registerQuery()` that is a
method of another object or of a parent class.

**Why.** The SDK binds a handler to the workflow object. PHP does not permit this for such a method, so each message
fails.

**What to do.** Give an arrow function that calls the method.

### side-effect-state

**What.** The closure of `Workflow::sideEffect()` changes data that it did not make: a property, a captured reference, a
static property or an object from outside.

**Why.** A replay does not run the closure. It gives the recorded result to the workflow, and the write does not occur. Thus
the workflow has different data after a replay.

**What to do.** Return the value from the closure. Write it to the property after the `yield`. A cache that only the closure
reads is no finding.

### side-effect-command

**What.** The closure of `Workflow::sideEffect()` starts an activity, a timer, a child workflow or a scope, or it has a
`yield`.

**Why.** The SDK refuses a command in the closure and throws an `IllegalStateException`. A replay does not run the closure,
so it cannot send the same command. A `yield` makes the closure a generator, and the SDK does not run it.

**What to do.** Call the activity or the timer in the workflow with `yield`. Keep only a short local calculation in the
closure.

### side-effect-failure

**What.** A `throw` that the closure of `Workflow::sideEffect()` does not catch, also in a method that the closure calls. The
finding is certain when the closure never returns. A call that can fail is no finding.

**Why.** The SDK records the result of the closure only when the closure returns. When it throws, there is no result in the
history, the workflow task fails, and the workflow cannot catch the error.

**What to do.** Catch the error in the closure and return a value for it, for example `null`. Use an activity for work that
can fail.

### version-not-awaited

**What.** The code compares or calculates with the promise of `Workflow::getVersion()`, uses it as a condition, or sends it
to an activity.

**Why.** `Workflow::getVersion()` gives a promise. The comparison reads the promise object and not the version, so all runs
take the same branch.

**What to do.** Write `yield Workflow::getVersion()`.

### query-state

**What.** A query changes the data of the workflow, a captured reference or an object that lives longer than the query.

**Why.** A replay does not run queries. After a replay the workflow has different data, and it can send different commands.

**What to do.** Calculate the answer from the data and do not change it. Make a copy before you sort or remove. Use a signal
or an update to change data. A cache that only queries read is no finding. A counter is a finding, because its value is
different after a replay.

### validator-state

**What.** The validator of an update changes the data of the workflow, a captured reference or an object that lives longer
than the call.

**Why.** A replay does not run a validator. It runs only the handler of an update that the validator accepted.

**What to do.** Only read the data in the validator, and throw to refuse the update. Write the data in the handler.

### handler-command

**What.** A query or the validator of an update starts an activity, a timer, a child workflow or a scope, writes a memo or
search attributes, waits, or has a `yield`.

**Why.** The SDK refuses a command there and throws an `IllegalStateException`. A replay runs neither of them, so it cannot
send the same command. A `yield` makes the method a generator, and the SDK does not run it: a validator with a `yield` refuses
no update.

**What to do.** Send the command from a signal, from the handler of an update or from the workflow method.

### client-in-workflow

**What.** A call of a client in workflow code: `WorkflowClient`, `ScheduleClient`, `ActivityClient`, `ServiceClient`, and the
stubs and handles that they give. The rule also operates when the SDK is not in `vendor`.

**Why.** A client calls the server through the network. Each replay does the call again, and the call stops all workflows of
the worker while it waits.

**What to do.** Start a workflow with a child workflow. Send a signal with `Workflow::newExternalWorkflowStub()`. Do all
other calls of a client in an activity.
