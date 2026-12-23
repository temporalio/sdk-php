# Model

- Use `Promise::reject($error)` with a throwable. For `Promise::any`, an empty list gives a length error.
  If all promises fail, `count($error)` gives the number of failures.
- `Promise::some($promises, $count)` keeps the keys of the first successful promises in completion order.
  A count below one gives an empty array. A count above the list size gives a length error.
  The promise fails as soon as too few promises can still succeed.
- Each `yield` of one promise gives the same object, also through `Promise::any` and `Promise::race`. A callback
  of `then` gets this object after the first `yield`. Before it, the check stops with an error. The converter
  refuses `return $promise` when the promise gives an object and the statement does not start the operation.
- The model accepts pure closure literals for `then`, `otherwise` and `always` on activity promises.
  A pure `always` callback keeps the original result or failure. The model does not run callback effects.

- A model step runs one workflow task, records a lost attempt or leaves the state unchanged (`Idle`).
  A workflow task takes a batch of events and produces SDK commands in order.
- The converter reads only the code that the workflow can run. The type of a property comes from its default value
  and from the assignments in the methods of the class. A private method without attributes, which no code of the
  class names in a call, in a callable or in a text, gives no type: PHP never runs it.
- `runtime/WorkflowRuntime.tla` describes the coroutines, promises, scopes and cancellation of the SDK.
- `runtime/PhpValues.tla` describes the PHP arrays and functions.
- A batch has the order of the RoadRunner plugin: signals and cancellation, then results, then updates.
- A running workflow with no pending reply can wait forever. Invariants still apply.
  The wait breaks an `eventually` rule only if the run never reaches its goal.
  If the world has no signals or updates, this wait also breaks [`StandardFinishes`](rules.md#standard-checks) unless the bound stops the run.
- `Opaque` replaces a value that the model does not know, for example the result of a side effect.
  The converter refuses a condition on such a value.
- `getMessage()` of a caught error and of its `getPrevious()` gives the message that the workflow code gave to the
  error, also when the declared class is `\Throwable` or the error was thrown again. For an SDK failure, for example
  `ActivityFailure`, the message is a value that the model does not know.
- A caught error, the result of `getPrevious()` and a value of `??` on such values are instances of `\Throwable`.
  They fit a parameter of the type `\Throwable`. The model keeps one type for a variable in a function: a name that
  catches two classes has the type of a throwable with no known class.
- `getOriginalMessage()` of an SDK failure gives the text of the SDK: an empty text for `ActivityFailure` and
  `ChildWorkflowFailure`, and the message for `CanceledFailure`. On `$e->getPrevious()` of an `ActivityFailure` or a
  `ChildWorkflowFailure`, `getOriginalMessage()`, `getType()` and `isNonRetryable()` of the `ApplicationFailure` give
  the message of the option `failures`, an empty text and `false`. In other cases, for example an `ApplicationFailure`
  that the workflow code makes, the check stops with an error that names the run engine.
- A `NexusOperationFailure` gives the message `nexus operation completed unsuccessfully` and the endpoint, the service,
  the operation and the token of the call. The converter refuses `new NexusOperationFailure()`.
- An unknown value with a declared class that is not an SDK type is data, for example the result of
  `$e->getMessage()`. Another unknown value can be a promise or a stub. The converter refuses a call on it
  as a statement, a static call with such a result as a statement, and its return from the workflow method,
  a handler, a method or a closure.
- An object argument of the workflow method, the `#[WorkflowInit]` constructor, a signal or an update
  gets its properties from the JSON object in `arguments` or in the signal or update arguments, as the JSON
  converter of the SDK does. An object result of an activity or a child workflow gets its properties from the
  JSON object in `results`. The model does not call the constructor. A public property gets the value of its key.
  A private or protected property keeps its default value, as the JSON converter of the SDK does.
  A property without a key and without a default value stays not initialized: the converter refuses a read of it.
  The converter stops with an error when a value does not fit the type of its property. A property of a union
  type of `int`, `string`, `bool` and `array` gets a value that fits exactly one member. The converter refuses
  another union type, a property with a `#[Marshal...]` or `#[Scope]` attribute, a property hook,
  and an object argument of an update validator.
- An enum case is an object. The model keeps it as `{"name": ..., "value": ...}`, as the JSON converter of the SDK
  encodes it. A JSON value of an enum argument, result or property is such an object, or a backing value for a property.
  An argument of the workflow method that has an enum type accepts only `{"name": <case>}`, because the JSON converter
  of the SDK reads only the case name there. The converter refuses another JSON value, and the workflow fails with it.
- `instanceof` is `false` for an integer, a text, a boolean, an array and `null`. For an object it is `true` when the
  declared class is the class or a subclass of it, and `false` when the declared class is `final` and is not. The converter
  refuses other cases.
- A closure, an arrow function or a first-class callable of an own method can go to another method as an argument, sit
  in a property or come back from a method. Its call gets the variables of its `use` list and its `$this` from the code
  that makes it. When more than one closure can reach a call, the model runs each of them. The set of closures at a call
  does not follow the order of the code, so a call can run a closure that PHP never gives there. The converter refuses a
  closure with a `use` by reference that another method calls, and a generator closure that another method calls and
  does not yield at once.
- `instanceof` of a class that has no source in the project and in `vendor` is `false` for a value that the model knows,
  because PHP does not load the class for the test. The converter does not convert the branch that this test excludes:
  an `if` branch, the right side of `&&`, a ternary branch and a `match (true)` arm. For a value that the model does not
  know, the test stays a refusal.
- A read of a static property of a project class gives its default value when no project code changes the property.
  A change is an assignment, `++`, `--`, `unset()`, a reference, and a pass to a parameter by reference or to a call
  that the converter cannot resolve. The converter also takes each `X::$name` in a PHP file outside the autoload of the
  project, and each dynamic static property, as a change. It refuses a read of a changed property and names the change.
  A class or a trait that a project file declares is a project class, also when the file declares more than one class.
- A named argument of a call of an own method, a static method, a closure, a constructor or a stub binds to the parameter
  of that name. `...` with a literal array binds its text keys by name, as in PHP. A name that a positional argument or an
  earlier named argument gives raises the `Error` of PHP `Named parameter $x overwrites previous argument`. A name that the
  method does not declare raises `Unknown named parameter $x`. On a stub, a name that a positional argument gives or that
  the method does not declare is a refusal, because the SDK orders the arguments itself. A positional argument after a named argument or after `...`, and `...` after a named
  argument, stop the converter with the compile error of PHP. The converter refuses a named argument of a method with a
  variadic parameter and a named argument after `...` with a value that is not a literal array.
- A variadic parameter is a list of its values in each method, handler and closure. With no value it is `[]`. Each value
  must fit the element type, as in PHP. A value of the option `arguments`, of a signal, an update or a query that does
  not fit stops the converter, and the message gives its position. The converter refuses a call with a value that can
  fail the element type.
- Named arguments of a call of a typed activity stub, child workflow stub or continue-as-new stub go in the order of the
  parameters, and a parameter with no argument gets its default value, as `Reflection::orderArguments()` of the SDK does.
  The converter refuses a name that the method does not declare, a name of a parameter that a positional argument
  gives, a missing argument of a parameter with no default value, and a method with a variadic parameter.
- The refusal of a call on a value that the model does not know names where the value comes from: a class that has no
  source in the project, a function that the project and its installed packages do not define, or a method that returns
  a type that the model does not know. The converter reads the sources from the `autoload` and `autoload-dev` entries of
  `composer.json` and from `vendor/composer/installed.json`.
- A method of a `#[LocalActivityInterface]` interface on a stub with `LocalActivityOptions` sends `ExecuteLocalActivity`, and
  `Workflow::executeActivity()` with `LocalActivityOptions` too. A local activity gets its results and failures from the
  options as an activity does. It has no lost attempts, and a cancellation does not wait for it. The converter refuses a
  local activity interface with other options, an activity interface with `LocalActivityOptions`, an untyped activity
  stub with `LocalActivityOptions` and a variable that gets local and other activity stubs.
- A loop with a condition that is always true and an empty body is a refusal: the workflow task never ends.
- The condition closure of `Workflow::await()` or `Workflow::awaitWithTimeout()` can read a typed property of `$this`
  without a default value in two cases: the routine assigns the property in an earlier statement on the path to the
  await, or the first closure returns an expression that reads the property outside `&&`, `||` and `??`. In the second
  case the model raises the PHP `Error` "must not be accessed before initialization" at the await, as the SDK does
  when it calls the closure. The converter refuses the read when the class unsets the property, and in other places of
  a condition.
- `Workflow::isReplaying()` is `false` in a check and `true` in `compatible`, `conform` and `replay`. In the condition of
  an `if` statement, the code under it can only write to the logger of `Workflow::getLogger()`.
- `...` unpacks an array literal, and a local variable that gets one array literal without keys in a statement of the
  method body and is only unpacked after it. A built-in function that gets another array with `...` gives a value
  that the model does not know.
- `Workflow::newUntypedChildWorkflowStub()` supports `execute()` and `signal()`. The converter refuses `start()`,
  `getResult()` and `getExecution()`.
- `Workflow::newNexusServiceStub()` supports the operations of an interface with `#[Service]`.
  `Workflow::newUntypedNexusServiceStub()` supports `execute()` and `start()`. The endpoint, the service and the
  cancellation type must be constant. See [Nexus operations](engines.md#nexus-operations).
- The converter reads the docblock of a foreign class: `@method` gives the type of a call to a method that the class
  does not declare, and `@return ActivityProxy<T>` or `ChildWorkflowProxy<T>` with a `@template T` bound by a
  `class-string<T>` argument makes a stub. A `@var` or `@return` with `ActivityProxy<X>` or `X|ActivityProxy`
  types a property or a method that has no other stub. The model does not run the body of such a foreign method.
- When the model sends an object, for example as an activity argument, the docblock of an `array` property gives the
  class of its elements: `@var list<Line>`, `@var Line[]`, `@var array<string, Line>` or a nullable form such as
  `@var list<Line>|null`. For a promoted constructor parameter, the `@var` before the parameter or the
  `@param list<Line> $items` of the constructor gives it. Elements that are arrays, for example in a decoded result, go
  out as arrays, also in a list that has objects too.
- A method or a property of a trait is a member of the class that uses the trait.
  `use Part { run as baseRun; }` gives the class the method `baseRun()` with the code of `run()`. The converter refuses
  `insteadof` and `as` with a visibility.
- By default, an activity without `results` gets these values from its return type: `null` for `void`, `true` and `false` for `bool`,
  `true` for `true`, `false` for `false`, `1` for `int`, the name of the activity for `string`. For a class of the
  project it gives a JSON object with each public property: the default value of the property, else the value of the
  property type by the same rules, `null` for a nullable type and the first case for an enum. When the calls of one
  activity ask different return types, the converter stops with
  `The calls of <name> ask different result types. Set the results of <name>. Give the option "results": {"<name>": [<result>]}.`
- Use `yield Workflow::getVersion('swap', Workflow::DEFAULT_VERSION, 1)` with a constant text ID and constant integer bounds.
  In `check`, the first call for each ID returns the maximum version. Further calls return the same value in that run.
  The call resumes in the same workflow task. Rules do not count the version marker or its search attribute update.
  The converter refuses a call with a minimum version larger than its maximum version, because the Go SDK of the
  RoadRunner plugin fails each workflow task at this call. A negative bound, for example `Workflow::DEFAULT_VERSION`, is valid.
- A call on the logger of the workflow does nothing. The model keeps the effects of its arguments.
- A side effect with a value that the model does not know does not run its closure. The converter refuses such a
  closure when it changes a property, a variable that it uses by reference, or an object.
- A default value of a parameter comes from the class that declares the method.
- A constant of the same file, from `const` or `define()`, is its value.
- The text functions `trim`, `strtolower`, `strtoupper`, `strlen` and `mb_strlen` know only ASCII text.
  The check stops with an error for another text. `trim` uses no second argument.
- `is_array`, `is_string`, `is_int` and `is_bool` need a value with a known type.
- `array_filter` without a callback keeps the values that are true in PHP, with their keys. The converter refuses a
  value that the model does not know, as in a condition.
- `intdiv` rounds toward zero. A divisor of zero raises the `DivisionByZeroError` of PHP. The converter refuses
  `intdiv` with an argument that the model does not know and `intdiv` in a condition.
- The converter refuses `abs`, `min`, `max` and `intdiv` with an argument that is not an integer, `count`,
  `array_values`, `array_keys`, `array_slice`, `array_shift`, `array_pop`, `array_filter`, `array_fill_keys`,
  `in_array` and `array_key_exists` with an argument that is not an array, and `array_sum` with an argument that is
  not an array of integers. PHP raises a `TypeError` for some of these values, and the model does not convert the
  others.
- The converter refuses an argument that the model does not know, for example an operation result with no return
  type, for a PHP function that the model describes, except `count()`. PHP raises a `TypeError` for some of these values.
  `is_null`, `is_array`, `is_string`, `is_int`, `is_bool`, the first argument of `in_array` and the second argument of
  `array_fill_keys` accept such a value.
- `null` in arithmetic is `0`, as in PHP. A comparison of `null` with an integer compares two booleans, as in PHP.
  For example, `null < -1` is `true`.
- `sprintf` with fewer arguments than conversions raises the `ArgumentCountError` of PHP.
- A call of a function that the project, its installed packages and PHP do not define, for example `config()` of a
  framework that is not installed, gives a value that the model does not know. The model assumes that the function
  sends no command, changes no workflow state and raises no PHP error, and each outcome names the call in
  `assumptions`. The list of PHP
  functions comes from the stubs of `mago-prelude` (`scripts/functions.py` makes `src/functions.txt`).
- A PHP function that the model does not know gives a value that the model does not know. For example, the model takes
  the value of `time()` as an unknown `int`. The type comes from the return type in the stubs, so a method with the
  return type `int` can return `time()`. `lint` reports such a call as a `wall clock` value. Such a function can raise
  a PHP `\Error`, for example a `TypeError` for an argument of an incorrect type. Each outcome of the model engine
  names each call place in `assumptions`: `The tool does not know the function <name>() in <File>.php:<line>. It
  assumes that the call raises no PHP error.` The converter refuses such a
  call when an argument is an object, a closure or a `mixed` value, and when a variable, a property or an array element
  goes to a parameter by reference. The positions of the parameters by reference come from the same stubs. A function of the project or of an installed package
  stays a refusal, also when the call has no namespace.
  A function with an effect outside the workflow, for example `file_put_contents()`, follows the same rule. The model does
  not make the effect, and the run engine executes the call for real. `lint` reports the call.
- A start argument or a result for which the options and the declared type give no value is a value that the model does
  not know. Examples are an argument without a type and a result of the type `float`. `assumptions` names it: `The tool
  has no value for the argument $<name> of <Class>::<method>() in <File>.php:<line>. It takes the argument as a value that
  the model does not know.`
  The text for a result is `The tool has no value for the result of <name> in <File>.php:<line>. It takes the result as a
  value that the model does not know.` The place is the first call. When one name has calls with and without a value, the
  converter refuses the name.
- An unknown value can go to a parameter, a typed property or a return value of a declared type. `assumptions` names the
  place: `The tool does not know the value of <place> in <File>.php:<line>. It assumes that the value fits the type
  <type>.` The converter refuses it when the known type of the value cannot fit, for example an unknown `string` for an
  `int`, when the value can be `null` and the type has no `null`, and when the type is a union.
- A declared type does not make an unknown value known. When one write to a property gives an unknown value, each read
  of this property in each object of the class gives an unknown value. The same applies to a parameter of a closure and
  to the message of an exception class that the code creates with an unknown message.
- An array that gets an element with an unknown key is an unknown value as a whole. A read with an unknown key gives an
  unknown value. The code can build such an array, return it and give it to an activity. A condition on it and `unset()`
  with an unknown key are refusals.
- These expressions give an unknown value, and `assumptions` names the place: the text of an object, `clone` of an object,
  a property of a promise, `count()` of an unknown value or of a `Countable` object, a constant or a default value that
  the converter does not compute, for example `'a' . 'b'`, and a method of a variable that holds an object in one place
  and a promise in another place.
- The converter does not take a method call as an unknown value when the method can send a command or change an object.
  Thus it refuses the text, the `count()` or a method of an unknown object of a project class when the method has a
  `yield`, `new`, a closure, a write to a property, a call of a function that the model does not describe, or a call of
  a method of another object. It also refuses `clone` of a class with `__clone()`.
- A read of an array element gives a value that can be `null`, unless the code gives the literal key to a literal array.
  The converter refuses such a value where PHP can raise a type error, for example as an argument of the type `int`.
- A condition, a loop, an await closure, an activity ID or a child workflow ID that is an unknown value is a refusal.
- The converter does not read the argument of an option setter that the model does not use, for example
  `withBackoffCoefficient()`. The model uses `withActivityId()`, `withWorkflowId()`, `withCancellationType()` and
  `withMaximumAttempts()` in `withRetryOptions()`. It reads them also through a method of the workflow or a static
  method with one `return` statement that returns the options or the retry options. A fluent builder of a package
  with `@method self with...()` setters gives these options to the stub that its documented method makes. This
  includes a builder that a static method of the project returns.
- A method of an installed package with `@return ActivityProxy<T>` and `@template T` gives the stub of the class in
  its `class-string<T>` argument. The converter does not read the body of such a method.
- A `string` parameter of a method that gets a constant class name, for example `Payments::class`, keeps that name in
  the method. Then `Workflow::newActivityStub($class)` or a documented builder method in that method makes the stub of
  that class. When two calls give different names, the stub class is not constant and the converter refuses it.
- The result of an activity or a child workflow with no return type and no `#[ReturnType]`, and with no `results`, is a
  value that the model does not know. The workflow can return it, store it, give it to another operation or discard
  it. A condition, a `foreach` or another read of the value stops the conversion with the name of the operation and
  the action `Declare the return type of the operation, or give the option "results" for it.` A rule that compares
  such a result with a value stops with an error.
- `Workflow::upsertSearchAttributes()`, `Workflow::upsertTypedSearchAttributes()` and `Workflow::upsertMemo()` send a
  command with no answer. An empty literal array, or no typed update, sends no command. The converter refuses an array
  that is not a literal. A compatibility check compares these commands by kind and position, not by value.
- A nullsafe method call `$x?->m()` on a variable or a property gives `null` when the value is `null`. The converter
  refuses a nullsafe call on another value.
- A nullsafe property read `$x?->p` gives `null` when `$x` is `null`. In a condition, `null` is `false`, as in PHP.
- A `new` expression as the default value of a parameter makes a new object at each call.
- The converter refuses `$this` in a static closure. PHP raises an `Error` there.
- A `match` with no arm for its value raises the `UnhandledMatchError` of PHP. For an enum subject the message is a
  value that the model does not know, because the text differs between PHP versions.
- A text with an interpolated value that the model does not know, and the result of a method with a declared `int`,
  `string` or `bool` type that returns a value that the model does not know, is a value that the model does not know.
- `new DateTimeZone`, `new DateInterval` and `new DateTimeImmutable` give an object that the model does not know.
- A variable that holds objects of different classes, for example a variable that the workflow uses again for another
  result, allows a read of a property that each of the classes declares.
- An array literal with only text keys keeps the type of each key. A read with a constant text key gets the type of
  that key. A change of an element with an index makes the types of all keys one type again.
- The JSON converter of the SDK gives arrays, not objects, for the elements of an `array` property without
  `#[MarshalArray]`, also when a docblock names an element class. The converter refuses a property read on such an element.
- The converter reads the `psr-4`, `classmap` and `files` autoload entries of the project and of the installed packages.

## Limits

- The check covers only the environment in the options. A larger `batchSize` or `maxMessages` can show more errors.
- `maxOperations` stops an open run that starts more operations. Set it for a workflow with an endless loop.
  Invariants still apply at the stopping state. When the bound stops a run, each check without a violation is
  `undetermined`, see [Limits of a run](usage.md#limits-of-a-run). For `<rule>Reaches`, some run must reach the goal. The stopping state counts.
  For `leadsTo`, `<rule>Applies` needs a state where the condition holds before the bound stops the run.
  See [Engines](engines.md#engines) for the child workflow count.
  The converter refuses `properties` together with `maxOperations`. Write a rule instead.
- A lost attempt needs one more attempt. When the activity options contain
  `withRetryOptions(RetryOptions::new()->withMaximumAttempts(N))` with a constant `N > 0`, an activity loses at most
  `N - 1` attempts. Each call uses the limit of its own stub: when two stubs call one activity type, each call has
  the limit of the stub that starts it. `N` can be a local variable or a constant that gets one constant value.
  When `N` is not constant, the call has no limit of its own: the check takes every count of lost attempts that
  `lostAttempts` permits, and the outcomes name this in `assumptions`. The converter refuses a variable that gets
  stubs with different retry limits.
- A stub that a foreign builder makes has the options of a stub without retry options: the model does not read
  a retry limit or a cancellation type that the builder sets.
  The activity ID of such a stub is not known. `compatible` refuses an activity call on such a stub.
- An integer that does not fit the checker stops the check with an error. PHP uses a float when an integer exceeds the PHP integer range.
- The converter stops with the file and the line when it does not know a PHP construct.
- The value of a timer is an `EncodedValues` object of the SDK. The model knows it only as the result of the workflow
  or as an argument: then it is `[]`, as the JSON converter of the SDK gives.
- The check stops with an error in these conditions. The error text names the check and the rule, for example
  `The check Ends of the rule Ends stops with an error: <reason>`:
  - A text key starts with a digit or `-` at runtime. The model accepts literal keys such as `"1abc"`.
  - Two exceptions in one chain are equal.
  - An update validator changes the workflow.
- PHP keeps the next key of an array after `unset`, also in a copy of the array. The model does not keep it. Thus the
  converter refuses a workflow that contains `unset` of an array element and also adds a value without a key (`$a[] = ...`).
- Each call to `Workflow::now()` in one frame returns the same object. A reply to a side effect or a cancel command
  starts a new frame in the same task. The time stays the same, but the object changes. Each later task has a later time.
  The model compares task times by order. Arithmetic, `format`, `getTimestamp` and `diff` give unknown values.
  `setTimezone`, `modify`, `add`, `sub`, `setTime` and `setDate` give an unknown time value. The model does not
  compare such a value.
  The run engine advances the clock by one second per task.
- The model does not measure elapsed time. A timer can fire at each moment.
- A timer of zero duration ends in the same workflow task, and a timer of a negative duration fails at once, as in
  the run engine. When the model does not know the duration (`Opaque`), the timer is an operation that a later
  workflow task answers.
- An interval can be a static property of a string type that no code changes. The model reads its default value as
  a text interval, for example `'4 hour'`.
- The SDK reads a negative integer interval in its own way: `Workflow::timer(-1)` sends `-90061` seconds. The model
  sends the same value for a constant. For a variable, the model takes the value as seconds. Thus the failure message
  of the model is different from the run engine.
