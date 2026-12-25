# Model

- Use `Promise::reject($error)` with a throwable. For `Promise::any`, an empty list gives a length error.
  If all promises fail, `count($error)` gives the number of failures.
- `Promise::some($promises, $count)` keeps the keys of the first successful promises in completion order.
  A count below one gives an empty array. A count above the list size gives a length error.
  The promise fails as soon as too few promises can still succeed.
- `Promise::map()` calls its callback with the value of each promise that succeeds, and keeps the keys.
  `Promise::reduce()` takes the values in the order of the list. Its callback gets the carry, the value, the index and the
  total. A plain value and a promise can be in one list.
  The converter refuses a generator as the list of `Promise::all()`, `any()`, `some()`, `map()`, `reduce()` and `race()`.
- `$promise->cancel()` cancels the operation that the promise waits for.
- `$scope->onCancel()` calls its callback when the scope gets the cancel, or at once when the scope is cancelled
  before the call. The model stops with an error when the callback throws, for example because it starts an operation
  in the cancelled scope. The converter refuses a callback that is a generator or that needs a `Throwable`.
- A scope that is cancelled after its end gives a `CanceledFailure` at the next `yield` of the scope, as the SDK does.
- `yield $mutex` waits until the mutex has no lock, as `Workflow::await($mutex)` does.
- Each `yield` of one promise gives the same object, also through `Promise::any` and `Promise::race`. A callback
  of `then` gets this object after the first `yield`. Before it, the check stops with an error. The converter
  refuses `return $promise` when the promise gives an object and the statement does not start the operation.
- The model accepts closures for `then`, `otherwise` and `always` on promises. A callback can change the workflow
  and start operations. A promise that a callback returns settles the promise of the call. An `always` callback
  keeps the original result or failure.

- A model step runs one workflow task, records a lost attempt or leaves the state unchanged (`Idle`).
  A workflow task takes a batch of events and produces SDK commands in order.
- The converter reads only the code that the workflow can run. The type of a property comes from its default value
  and from the assignments in the methods of the class and in the other code that the workflow runs. A private method
  without attributes, which no code of the class names in a call, in a callable or in a text, gives no type: PHP never
  runs it.
- `runtime/WorkflowRuntime.tla` describes the coroutines, promises, scopes and cancellation of the SDK, and the order rules
  of the RoadRunner plugin.
- `runtime/Server.tla` describes the server: the operations, their results, the messages and the events that can come next.
- `runtime/Choices.tla` describes the answers on unknown data.
- `runtime/Values.tla` describes the values that all languages share.
- `runtime/PhpValues.tla` describes the PHP arrays and functions.
- A batch has the order of the RoadRunner plugin: signals and cancellation, then results, then updates.
  The plugin groups the updates of one batch by name, so updates of one name stay together. The order of the names is free.
- A child workflow answers a cancellation itself, with each cancellation type: `RequestCancelExternalWorkflow` goes to the
  child, and the call stays open until the child ends. The child can end with a result, a failure or a
  `ChildWorkflowFailure` whose previous failure is a `CanceledFailure`. When the workflow cancels the child in the
  workflow task that sent the child command, the child never starts and the call gets no reply. The start of a child, a
  signal to another workflow and a cancellation of an external workflow ignore the cancellation of their scope.
- A child workflow can start and end before the next workflow task. Then one batch has the start reply and the result
  or the failure, and the pair counts as one event of `batchSize`. The failure `child workflow execution already started`
  in `failures` of the child type is a child workflow that does not start: the result and the start fail in one batch.
- A running workflow with no pending reply can wait forever. Invariants still apply.
  The wait breaks an `eventually` rule only if the run never reaches its goal.
  If the world has no signals or updates, this wait also breaks [`StandardFinishes`](rules.md#standard-checks) unless the bound stops the run.
- `Opaque` replaces a value that the model does not know, for example the result of a side effect.
  For a condition on such a value, the model takes both branches, see [Unknown conditions](#unknown-conditions).
- `getMessage()` of a caught error and of its `getPrevious()` gives the message that the workflow code gave to the
  error, also when the declared class is `\Throwable` or the error was thrown again. For an SDK failure, for example
  `ActivityFailure`, the message is a value that the model does not know.
- A caught error, the result of `getPrevious()` and a value of `??` on such values are instances of `\Throwable`.
  They fit a parameter of the type `\Throwable`. The model keeps one type for a variable in a function: a name that
  catches two classes has the type of a throwable with no known class.
- `getOriginalMessage()` gives an empty text for `ActivityFailure` and `ChildWorkflowFailure`, and the message for
  `CanceledFailure`. The getters of the other failures are in [Failures of operations](#failures-of-operations).
- A promise, a deferred, a scope or a stub in the arguments or in the result of an operation, also in an array, is an
  unknown value that `assumptions` names. The operation does not wait for the promise.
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
  The elements of an `array` property have the types of the JSON values. A JSON object in it has one type for each key.
  A property without a key and without a default value stays not initialized: the converter refuses a read of it.
  The converter stops with an error when a value does not fit the type of its property. A property of a union
  type of `int`, `string`, `bool` and `array` gets a value that fits exactly one member. The converter refuses
  another union type, a property with a `#[Marshal...]` or `#[Scope]` attribute, a property hook,
  and an object argument of an update validator.
- The SDK decodes the start arguments with the parameter types of the workflow method, also for the `#[WorkflowInit]`
  constructor. When the constructor has more parameters than the workflow method, the SDK decodes the other arguments
  without a type. An `int`, a `string` and a `bool` stay the same. An object or an enum becomes a `stdClass`, or a text for a
  date, so the constructor raises a `TypeError` and no run gets to the workflow method. The model gives this error for a
  parameter with a class type that is not nullable and has no default value, and `assumptions` gives the reason. Declare the same parameters in the
  workflow method.
- A workflow can wait for a mutex with `yield $mutex`. It is the same as `yield Workflow::await($mutex)`.
- The type name in `Workflow::continueAsNew(Workflow::getInfo()->type->name)` is the name of the running workflow.
- A generator method without parameters can call itself, for example `return yield $this();` after a timer. The call
  starts the method again as a new coroutine. The converter refuses each other recursion.
- An enum case is an object. The model keeps it as `{"name": ..., "value": ...}`, as the JSON converter of the SDK
  encodes it. A JSON value of an enum argument, result or property is such an object, or a backing value for a property.
  An argument of the workflow method that has an enum type accepts only `{"name": <case>}`, because the JSON converter
  of the SDK reads only the case name there. The converter refuses another JSON value, and the workflow fails with it.
- `instanceof` is `false` for an integer, a text, a boolean, an array and `null`. For an object it is `true` when the
  declared class is the class or a subclass of it, and `false` when the declared class is `final` and is not. For a
  value with an unknown type or class the answer is unknown. The converter refuses other cases. `$x instanceof $name`
  follows the constant class name that the variable or the parameter gets.
- A closure, an arrow function or a first-class callable of an own method can go to another method as an argument, sit
  in a property or come back from a method. Its call gets the variables of its `use` list and its `$this` from the code
  that makes it. When more than one closure can reach a call, the model runs each of them. The set of closures at a call
  does not follow the order of the code, so a call can run a closure that PHP never gives there. The converter refuses a
  generator closure that another method calls and does not yield at once.
- A callable array, a text such as `'App\Prices::round'` and the name of a PHP function are the same as a closure that
  calls this method or this function. This applies when the code puts the value in a local variable or in a `private`
  property, also after `??`, or gives it to a `callable` parameter of an own method. The code can only call the value,
  compare it with `null`, copy it to such a place, or give it to `array_map()`, to a promise or to `Workflow`. When the
  code reads the value in a different way, for example with `is_array()`, the value stays an array or a text, and the
  converter refuses the call. A method of the facade also works: `[Workflow::class, 'newActivityStub']` gives the stub of the
  class in the argument of the call. The SDK and another class cannot call a method that is not public through an
  array or a text, so the converter refuses such a value there. It also refuses a name that it does not know.
- Each call of a method or a closure starts without the values of an earlier call. This is true also in a loop: a
  local variable that has no value yet is `null`, and `isset()` of it is `false`.
- A `use` by reference shares one variable between the closure and the function that makes it. Each call of this function
  has its own variable. The variable stays after the function returns, and each method can call the closure.
- An own method can change a local variable through a parameter by reference. The call must be `$this->name($x)`,
  `self::name($x)` or `static::name($x)`, and the class of the call must declare the method. The converter refuses a
  property or an array element as the argument, a generator that runs later, and a parameter by reference that a closure
  captures by reference.
- `foreach ($items as $key => &$item)` changes the elements of a local array. `unset($item)` must be the next statement,
  because `$item` stays a reference to the last element without it. The loop body must not use `$items`. The converter
  refuses the loop in a `try` block, over an array that a closure captures by reference, and with a closure in the body
  that captures `$item`.
- The converter refuses `$a = &$b`, a reference in an array and `global`.
- `instanceof` of a class that has no source in the project and in `vendor` is `false` for a value that the model knows,
  because PHP does not load the class for the test. The converter does not convert the branch that this test excludes:
  an `if` branch, the right side of `&&`, a ternary branch and a `match (true)` arm. For a value that the model does not
  know, the answer is unknown.
- When a parent of the class of the value has no source, the answer of `instanceof` and of `catch` is unknown. The model
  runs both branches for an object. The converter refuses an exception, unless a known parent gives the answer.
- When the model assumes that a call raises no PHP error and the code has a `catch`, "No run starts x" is undetermined,
  because an exception of this call can go to the `catch` that starts x.
- A read of a static property of a project class gives its default value when no project code changes the property.
  A static property that project code changes lives longer than one run. Its read gives an unknown value, and
  `assumptions` names the place. The model does not follow the writes of the run. A change is an assignment, `++`, `--`, `unset()`, a reference, and a pass to a parameter by reference or to a call
  that the converter cannot resolve. The converter also takes each `X::$name` in a PHP file outside the autoload of the
  project, and each dynamic static property, as a change. A `static` variable of a function follows the same rule.
  A class or a trait that a project file declares is a project class, also when the file declares more than one class.
- A named argument of a call of an own method, a static method, a closure, a constructor or a stub binds to the parameter
  of that name. `...` with a literal array binds its text keys by name, as in PHP. A name that a positional argument or an
  earlier named argument gives raises the `Error` of PHP `Named parameter $x overwrites previous argument`. A name that the
  method does not declare raises `Unknown named parameter $x`. On a stub, the SDK orders the
  arguments itself, see the wrong calls of a stub below. A positional argument after a named argument or after `...`, and `...` after a named
  argument, stop the converter with the compile error of PHP. The converter refuses a named argument of a method with a
  variadic parameter and a named argument after `...` with a value that is not a literal array.
- A variadic parameter is a list of its values in each method, handler and closure. With no value it is `[]`. Each value
  must fit the element type, as in PHP. A value of the option `arguments`, of a signal, an update or a query that does
  not fit stops the converter, and the message gives its position. The converter refuses a call with a value that can
  fail the element type.
- Named arguments of a call of a typed activity stub, child workflow stub or continue-as-new stub go in the order of the
  parameters, and a parameter with no argument gets its default value, as `Reflection::orderArguments()` of the SDK does.
  The converter refuses a name that the method does not declare, because the SDK drops this argument without an error, and
  a method with a variadic parameter.
- A wrong call of a typed stub raises the exception of the SDK, and the check `StandardNoPhpError` reports it with the line of
  the call, also when the workflow catches the exception. These calls are wrong:
  - A method that the interface of the stub does not declare. The SDK compares the letter case, thus `Pay()` is not `pay()`.
    A child workflow stub accepts the workflow method one time, and after it the signal methods. An external stub accepts the
    signal methods. A Nexus stub accepts the methods with `#[Operation]`, and a continue-as-new stub accepts the workflow method.
  - A named argument for a parameter that has a positional argument, more arguments than parameters when one of them has a
    name, and named arguments without a parameter that has no default value.
  - Too few arguments without names. The SDK sends such a call, and the PHP code of the called method raises the
    `ArgumentCountError`. The report says that the activity or the called workflow raises it. The model compares the call with the declaration that the stub names.
- The refusal of a call on a value that the model does not know names where the value comes from: a class that has no
  source in the project, a function that the project and its installed packages do not define, or a method that returns
  a type that the model does not know. The converter reads the sources from the `autoload` and `autoload-dev` entries of
  `composer.json`, from `vendor/composer/installed.json` and from the [files outside the autoload](usage.md#classes-outside-the-autoload).
- A method of a `#[LocalActivityInterface]` interface on a stub with `LocalActivityOptions` sends `ExecuteLocalActivity`, and
  `Workflow::executeActivity()` with `LocalActivityOptions` too. A local activity gets its results and failures from the
  options as an activity does, but its failure is the cause itself, without an `ActivityFailure`. Its reply
  has a batch of its own, because the RoadRunner plugin sends it inside the workflow task. A lost attempt of a local
  activity is a run in a workflow task that fails: the retry limit does not limit it. A cancellation does not wait for a
  local activity. The converter refuses a
  local activity interface with other options, an activity interface with `LocalActivityOptions`, an untyped activity
  stub with `LocalActivityOptions` and a variable that gets local and other activity stubs.
- A loop with a condition that is always true and an empty body is a refusal: the workflow task never ends.
- The condition closure of `Workflow::await()` or `Workflow::awaitWithTimeout()` can read a typed property of `$this`
  without a default value in two cases: the routine assigns the property in an earlier statement on the path to the
  await, or the first closure returns an expression that reads the property outside `&&`, `||` and `??`. In the second
  case the model raises the PHP `Error` "must not be accessed before initialization" at the await, as the SDK does
  when it calls the closure. The converter refuses the read when the class unsets the property, and in other places of
  a condition.
- When a constructor with `#[WorkflowInit]` throws, the SDK still runs a handler whose message is in the same workflow task.
  A handler that reads a typed property then gets the PHP `Error` "must not be accessed before initialization" when a
  statement of the constructor before the assignment can throw.
- `Workflow::isReplaying()` is `false` in a check and `true` in `compatible`, `conform` and `replay`, and `assumptions`
  names each place, because a check does not see a replay. A branch on this value can break a replay. `twa lint` reports
  such a use. No assumption is necessary for an `if` with only calls of the logger of `Workflow::getLogger()` under it.
  `compatible` and `conform` refuse a call in another place, because they compare the commands of a replay with the
  commands of a first execution.
- `Workflow::getInstance()` gives the object of the workflow class.
- `Workflow::registerSignal()`, `registerQuery()`, `registerUpdate()` and their forms with `Dynamic` change the field
  `registry` of the state at the place of the call. The call can be in the constructor, in a method, in a handler, in
  a condition, in a loop or after a `yield`. A new handler replaces the handler of the same name.
  - A signal without a handler waits. The registration starts the handler for each waiting signal in the order of
    arrival, as the SDK does. An update without a handler gets the `LogicException` of the SDK. A query without a
    handler has no result.
  - A dynamic handler gets a message only when no handler has its name. The world gives the name: a name that the code
    does not declare is correct in `signals`, `updates` and a query of a rule only when the class has a dynamic handler
    or a registration with a calculated name.
  - The handler is a closure, a variable that holds a closure, or a method of an object that the model knows. The SDK
    calls a dynamic handler as it is. It binds each other handler to the workflow object first. PHP cannot bind a method
    of another object or of a parent class, thus each message to such a handler ends with a `BadMethodCallException`: a
    signal fails the workflow and an update fails. The converter refuses such a query handler.
  - The converter refuses a handler that registers itself, a name that the model does not know, and a registration in an
    object that is not the workflow. For a handler that is not dynamic, it also refuses a private member of a parent
    class, and a by-reference capture when the workflow method does not create the handler: PHP gives each call its own
    copy then.
- `Workflow::getInput()`, the second parameter of a dynamic handler and the parameter of a dynamic workflow hold the
  arguments of the world. `getValue()`, `getValues()`, `count()` and `isEmpty()` give exact values. An index outside the
  arguments raises the `OutOfBoundsException` of the SDK. The converter refuses a value that does not have the type of
  the call. The object itself, for example as the result of the workflow, is an unknown value, and `assumptions` names
  the place. The name of the type of a dynamic workflow is an unknown value.
- `Workflow::getUpdateContext()` is `null` in the workflow method and in a signal handler. In an update handler the ID of
  the update is an unknown value, because the client can choose it. `assumptions` names each place that reads it.
- A handler with `HandlerUnfinishedPolicy::Abandon` can run at the end of the workflow without a violation of
  `StandardHandlersFinishAtTheEnd`. `Workflow::allHandlersFinished()` counts it, as the SDK does.
- A call with `self::` or `parent::` keeps the late static class, so `static::` in the called method is the class of the
  first call. `[X::class, 'name']` calls the class `X`. When the code has an object of `X` or of a subclass, the call
  keeps the class of that object.
- A private member belongs to the class that contains the calling code. `$this->name()` in a parent calls the private
  method of the parent, also when the class of the object has a method with this name. A method of a trait belongs to the
  class that uses the trait. The converter refuses a private method, constant or property of a different class.
- A generator is one object, and its body runs one time. The converter refuses a generator in a variable that one path
  of the workflow can use more than one time. One use in each branch, and a new generator in the variable after a use,
  are correct. A read in a loop that does not make the generator, a read in a closure that gets the variable, and a
  generator in a property are refusals.
- `Workflow::getCurrentContext()` gives the context of the workflow. Its methods are the methods of `Workflow` with
  the same name.
- `...` unpacks an array literal, and a local variable that gets one array literal without keys in a statement of the
  method body and is only unpacked after it. A variadic parameter of an own function gets the exact values of another
  array. Each other parameter gets an unknown value, and `assumptions` says that the items fit the parameters. A
  built-in function that gets another array with `...` gives an unknown value. The converter refuses `...` with an array
  that contains objects or promises for a parameter that is not variadic, with an array that is not a literal in a call
  of the SDK, and in a built-in function that calls a callback or changes an argument.
- A variable can hold the name of a class, a method or a function, a callable array or a first-class callable, when
  each write to the variable in the method gives such a constant value. The value variable of a `foreach` over a literal
  array of such values, or over a constant `self::NAME` with such an array, is also such a variable. `new $class`, `$class::create()`,
  `$this->$method()`, `Workflow::$method()` and `$function()` then run the named code. When the variable has more than
  one possible name, the model compares the variable with each of them. A callable array and a function name also work
  as a callback of a promise and of the closure arguments of `Workflow`.
- `yield from` of an array yields each value and gives `null`. `yield from` of a `match` delegates to the arm that it selects.
- `Workflow::newUntypedChildWorkflowStub()` supports `execute()`, `start()`, `getResult()`, `getExecution()`,
  `signal()`, `getChildWorkflowType()` and `getOptions()`. A second start raises the `LogicException` of the SDK.
- `getExecution()->getID()` of a child workflow stub or an external workflow stub gives the ID when the code gives it as
  a constant text. `getExecution()->getID()` of an external workflow stub also gives the text of a variable. Another ID and
  each run ID are unknown.
- `getOptions()` of an activity stub gives an unknown value, and `assumptions` names the place.
- `Workflow::newExternalWorkflowStub()` and `Workflow::newUntypedExternalWorkflowStub()` send
  `SignalExternalWorkflow` and `CancelExternalWorkflow`. The model takes the answer as a success in a later workflow task.
  With the name of the signal in `failures`, a signal to an external or a child workflow can also fail with an
  `ApplicationFailure`, for example `{"note": ["unknown external workflow execution"]}`. The name `CancelExternalWorkflow`
  does the same for the cancellation of an external workflow. The failure applies to each operation with this name.
- The name of an operation can come from a finite set of constants in the code: a loop over a list, a list of steps, a
  property, a parameter, an enum case or a callback of `array_map`. This applies to `execute()` of an activity stub, to
  child workflows, to the signals of a child or an external workflow, to `continueAsNew()` and to Nexus operations. The
  model starts the operation with the name of the run, and each name of the set has its check `StandardStarts_<name>`.
  When no run starts such a name, this check is `undetermined` and not `violated`, because the set can hold more names
  than the runs take. When the model does not know the index or the element, each name of the set is possible.
- Each other name is unknown, for example a parameter of the workflow, the result of an activity or a name that grows in
  a loop. The model starts one operation with the name `some operation`. Its result is unknown and it can fail.
  `StandardStarts_<name>` has no check for it. `check` names the place in `assumptions`, and `compatible` and `conform`
  refuse such a workflow. `audit` shows `some operation` in the world, or the unknown name of a signal in `uncovered`.
- An activity ID or a child workflow ID that is not constant is unknown. `assumptions` names the place, and
  `compatible` does not compare the ID.
- `Workflow::newNexusServiceStub()` supports the operations of an interface with `#[Service]`.
  `Workflow::newUntypedNexusServiceStub()` supports `execute()` and `start()`. The endpoint, the service and the
  cancellation type must be constant. See [Nexus operations](#nexus-operations).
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
  `use Part { run as baseRun; }` gives the class the method `baseRun()` with the code of `run()`. `insteadof` selects
  the trait of a method, and `as` can also change the visibility.
- By default, an activity without `results` gets these values from its return type: `null` for `void`, `true` and `false` for `bool`,
  `true` for `true`, `false` for `false`, `1` for `int`, the name of the activity for `string`. For a class of the
  project it gives a JSON object with each public property: the default value of the property, else the value of the
  property type by the same rules, `null` for a nullable type and the first case for an enum. When the code reads other
  properties of this object, the activity gets more objects, so that each alternative of each of these properties is
  present at least one time: each case of an enum, both values of a `bool`, 0 and 1, `null` and one value. When a part of
  the type has no value, for example a property of the class `DateTimeImmutable`, the result is a value that the model
  does not know. When no run finishes, or no run starts an operation, with values that the tool chose in this way, the
  check is `undetermined` and its message names the activity. When the calls of one
  activity ask different return types, the converter stops with
  `The calls of <name> ask different result types. Set the results of <name>. Give the option "results": {"<name>": [<result>]}.`
- Use `yield Workflow::getVersion('swap', Workflow::DEFAULT_VERSION, 1)` with constant integer bounds.
  The ID is a constant text or a text that the model knows in each run, for example `'round-' . $round` with an `int`.
  In `check`, the first call for each ID returns the maximum version. Further calls return the same value in that run.
  The call resumes in the same workflow task. Rules do not count the version marker or its search attribute update.
  The converter refuses a call with a minimum version larger than its maximum version, because the Go SDK of the
  RoadRunner plugin fails each workflow task at this call. A negative bound, for example `Workflow::DEFAULT_VERSION`, is valid.
- A call on the logger of the workflow does nothing. The model keeps the effects of its arguments.
- A side effect with a value that the model does not know does not run its closure. The converter refuses such a
  closure when it changes a property, a variable that it uses by reference, or an object.
- A default value of a parameter comes from the class that declares the method.
- A constant of the same file, from `const` or `define()`, is its value.
- The library of PHP has no exact text result. `sprintf`, `implode`, `trim`, `strtolower`, `range`, `array_sum`,
  `array_slice`, `array_unique`, `array_chunk`, `end`, `reset` and the other functions of `src/php/takes.rs` give an
  unknown value of the type that PHP declares. They raise no PHP error when the types of the arguments fit.
  For other arguments, `assumptions` says that the call raises no PHP error.
- `in_array` compares the value with each element. With the argument `true` it compares as `===`. Without it, it
  compares integers, texts, booleans and `null` as `==` of PHP does. The check stops with an error for a text that can
  be a number and is not equal to the other value. For other elements the answer is unknown.
- `++` of `null` gives `1`, and `--` of `null` gives `null`, as in PHP.
- `is_array`, `is_string`, `is_int` and `is_bool` are exact for a value with a known type and for an element of a list with
  mixed items. For a value that the model does not know, they make a choice.
- `is_string(...)` and the first class callable of `boolval` or of another `is_` type test are closures of one argument that
  accept each type. `yield from $step()` runs a generator closure that a parameter holds.
- `$failure instanceof Refused` gives `$failure` the class `Refused` in the branch that the test selects: in the body of the
  `if`, on the right side of `&&` and after an `if` that leaves the function. The result of a method of a class of a
  package is a value that the model does not know.
- `array_merge(...$lists)` is exact for a known list of lists.
- `array_filter` without a callback keeps the values that are true in PHP, with their keys. For
  a value that the model does not know, see [Unknown conditions](#unknown-conditions).
- `intdiv`, `%`, `**`, `&`, `|`, `^`, `<<`, `>>` and `<=>` of integers follow PHP, also for negative numbers. A zero on
  the right side of `intdiv`, `%` or `/` raises the `DivisionByZeroError` of PHP, and a negative shift raises the
  `ArithmeticError`. In a condition, `%`, `<<` and `>>` with a right side that is not constant give an unknown value.
  For an unknown right side, `assumptions` says that the value is not zero or not negative.
- `<`, `<=`, `>`, `>=` and `<=>` are exact for integers and `null`. `==` and `!=` are exact for equal types where PHP
  and the model compare the same values. Each other comparison, for example of texts, arrays or objects, gives an unknown
  value. The converter refuses a comparison of an object with a `__toString()` that can have an effect.
- Arithmetic with a text gives an unknown number, and `assumptions` says that the text is a number. The union `+` of
  two arrays gives an unknown array.
- A float is an unknown value: a literal, arithmetic with a float, `(float)`, and `/`, except when the
  converter computes a constant integer. A float in `arguments`, `signals` and `updates` is an unknown value too, and
  `assumptions` names the argument or the property. The converter refuses a float for a parameter or a property of
  another type, and in an array that is the value of a property.
- `(int)` and `intval()` convert a text as PHP does, also the text of a float. A constant or a value of the world with
  more than nine digits gives an unknown integer. The check stops with an error when the workflow itself joins texts to
  such a number.
- `min` and `max` of other values than integers give an unknown value.
- The converter refuses `abs` and `intdiv` with an argument that is not an integer, and `count`, `array_values`,
  `array_keys`, `array_reverse`, `array_shift`, `array_pop` and `array_filter` with an argument that is not an array.
  PHP raises a `TypeError` for some of these values, and the model does not convert the others.
- The functions that move elements keep the elements, also promises and objects. `src/php/moves.rs` has one row for each
  function: `array_values`, `array_shift`, `array_pop`, `array_reverse`, `array_merge` and `array_keys`. `array_push` and
  `array_unshift` as a statement add their values to the array.
- `array_key_first`, `array_key_last` and `array_is_list` are exact for each array that the model knows, also with unknown
  values in it. For an unknown array they give an unknown value.
- An array literal can hold an unknown value beside integers, texts, booleans, `null`, enum cases, objects and arrays of these. The
  converter refuses such an array as a result when it also holds a closure, a promise or an exception.
- `array_shift` and `array_pop` of an unknown array give an unknown value, and the array stays unknown. A loop such as
  `while ($item = array_shift($queue))` then follows [Unknown conditions](#unknown-conditions).
- A call of library code that the model does not run gives an unknown value: a PHP function, a method or `new` of a PHP
  class, and code of an installed package. The model assumes that the call sends no command, changes no workflow state
  and raises no PHP error. The field `libraryCalls` of the outcome names each such call with its file and line, also
  a call with known arguments, for example `CarbonInterval::seconds(5)->divide(0)`. Such a call never changes the
  verdict of `StandardNoPhpError`, which tells about the code that the model ran. The list does not contain a call in a
  file of the SDK, a duration that the model knows, a PHP function without arguments, and a PHP function that the model
  describes when the types of its arguments are correct.
- `array_map` with one array, `array_filter`, `array_reduce` and `array_walk` use one common loop of `src/library.rs`. It
  calls the callback one time for each element, in the order of the array, so a callback can start operations.
  `src/php/callback_loops.rs` tells what the callback gets and what the result is. An unknown array with a callback that
  has no effect gives an unknown value. With a callback that can have an effect, the callback runs for zero, one or two
  unknown items.
- A sort function does not know the order. `sort`, `rsort`, `usort` and `shuffle` of a known array give an array of the
  same length with unknown items. `ksort`, `asort`, `uasort` and the other sorts that keep the keys, `array_splice` and
  the matches of `preg_match` give an unknown array. The converter refuses these functions for an array with promises
  or objects. It also refuses a callback of a sort that can have an effect or throw an exception, because the model does
  not know which items PHP compares.
- `echo` and `print` have no effect in the model.
- A read of a property with a `get` hook runs the hook. The hook can read other properties and call methods. The converter
  refuses a hook that writes a value or reads its own property, a write to a property with a hook, and a property with
  only a `set` hook.
- The converter refuses `exit` and `die`. They stop the PHP process of the worker. Temporal then runs the workflow task
  again, and the process stops again.
- `goto` works for a label in the same statement list or in a statement list around it. Another `goto` is a refusal.
- `from()` and `tryFrom()` of an enum are exact for a known value. `from()` with no case raises the `ValueError` of PHP
  with an unknown message. A method of an enum runs as a method of a class.
  With `strict_types`, `null` raises the `TypeError` of PHP. A property of an enum variable that is `null` gives `null`.
- A statement `$this->x = ...` at the top level of the constructor creates the property `x` when the class does not
  declare it.
- The doc comment `@var list<Parcel>` or `@param list<Parcel> $parcels` of an array property gives the class of each
  element when the model does not know the array. `assumptions` names the loop that uses the class, because the JSON
  converter of the SDK gives arrays as elements. Only a data converter of the project gives the objects.
- `null` in arithmetic is `0`, as in PHP. A comparison of `null` with an integer compares two booleans, as in PHP.
  For example, `null < -1` is `true`.
- `sprintf` with fewer arguments than conversions raises the `ArgumentCountError` of PHP.
- A call of a function that the project, its installed packages and PHP do not define, for example `config()` of a
  framework that is not installed, gives a value that the model does not know, and `libraryCalls` names it. A function
  that a file of the project defines in an `if` statement, for example `if (! function_exists('config'))`, also gives
  such a value, because the tool does not read its source. This is code of the project, so `assumptions` names the call
  and `StandardNoPhpError` is `undetermined` when a run gets to it. The list of PHP
  functions comes from the stubs of the crate `mago-prelude`. `build.rs` reads them during the build.
- `new` and a static call of a class with no source in the project give a value that the model does not know, for example
  `Yii::error('text')` when the package of `Yii` is not installed. `libraryCalls` names the call. The converter
  refuses the call when an argument is an object of the project, a closure, a promise, a scope, a stub or a `mixed`
  value. An activity or a child workflow with no source is a refusal.
- `new`, a method and a static method of a class of PHP that the model does not describe, for example `ReflectionClass` or
  `ArrayObject`, follow the same rule. The list of these classes comes from the same stubs. `new` of an exception class of PHP that the model does not describe is a refusal.
- A PHP function that the model does not know gives a value that the model does not know. For example, the model takes
  the value of `time()` as an unknown `int`. The type comes from the return type in the stubs, so a method with the
  return type `int` can return `time()`. `lint` reports such a call as a `wall clock` value. Such a function can raise
  a PHP `\Error`, for example a `TypeError` for an argument of an incorrect type, and `libraryCalls` names each call with
  an argument. The converter refuses such a
  call when an argument is an object, a closure or a `mixed` value, and when a variable, a property or an array element
  goes to a parameter by reference. The positions of the parameters by reference come from the same stubs. A function of the project or of an installed package
  stays a refusal, also when the call has no namespace.
  A function with an effect outside the workflow, for example `file_put_contents()`, follows the same rule. The model does
  not make the effect. `lint` reports the call.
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
  unknown value. The code can build such an array, return it and give it to an activity. `unset()`
  with an unknown key is a refusal. `unset()` of an element of an unknown array gives an unknown array, and
  `[$first, $second] = $rows` with an unknown array gives unknown values.
- An unknown element does not change the other elements of its array. In `$list = [1, $unknown]`, the value of `$list[0]` and
  `count($list)` stay known. This also applies to a write with a known key, `$list[] = 1`, `foreach` and `[$first] = $list`. When the
  workflow also uses `unset()` for an element of a known array, `$list[] = 1` makes a list with an unknown element an unknown array.
- `+`, `-`, `*`, `/`, `%`, `**`, `&`, `|`, `^`, `<<` and `>>` with an unknown operand give an unknown value. PHP raises a `TypeError` for some values, for example
  for a text that is not a number. `assumptions` names the place: `The tool does not know the operands of the operator
  <operator> in <File>.php:<line>. It assumes that the operation raises no PHP error.` When the type of each operand is
  `int`, `float`, `bool` or `null`, PHP raises no error and the tool makes no assumption.
- These expressions give an unknown value, and `assumptions` names the place: the text of an object, `clone` of an object of a package,
  `(object)` of an array,
  a property of a promise, `count()` of an unknown value or of a `Countable` object, a constant or a default value that
  the converter does not compute, for example `'a' . 'b'`, and a method of a variable that holds an object in one place
  and a promise in another place.
- The converter does not take a method call as an unknown value when the method can send a command or change an object.
  Thus it refuses the text, the `count()` or a method of an unknown object of a project class when the method has a
  `yield`, `new`, a closure, a write to a property, a call of a function that the model does not describe, or a call of
  a method of another object. A clone of a project object is exact, and `__clone()` runs on the new object.
- An anonymous class is a class with the name `<Parent>@anonymous <File>.php:<line>`.
- An exception class with its own constructor gets the message, the code and the previous exception that the constructor
  gives to `parent::__construct()`. When the converter cannot follow the message, it is an unknown message.
- A built-in function that calls a callback, for example `call_user_func()` or `array_udiff()`, is a refusal when the
  model does not know the callback.
- A read of an array element gives a value that can be `null`, unless the code gives the literal key to a literal array.
  The converter refuses such a value where PHP can raise a type error, for example as an argument of the type `int`.
- The argument of an option setter is a usual argument: its code runs in its place, its PHP error stops the run, and
  its value must fit the type of the parameter. The model does not keep the value of an option that it does not use, for example
  `withBackoffCoefficient()`. One form does not run: the argument calls a method of the project, the method takes a branch on
  data that the model does not know, and its code only calculates a value. It has no command, no write to a property, no
  `throw` and no loop other than `foreach`. The model assumes that such code ends and raises no PHP error, `assumptions`
  names it, and `StandardNoPhpError` is `undetermined`. The branches have no other result, and to try each of them would
  make each check of the workflow `possible` or `undetermined`. A choice between two constants in the argument, for example
  `$isUrgent ? 'fast' : 'slow'`, is also no branch. The model uses `withActivityId()`, `withWorkflowId()`, `withCancellationType()` and
  `withMaximumAttempts()` in `withRetryOptions()`. It reads them also through a method of the workflow or a static
  method with one `return` statement that returns the options or the retry options. The options can also be in a
  property that only one statement of the constructor sets, when the property is not public or is `readonly`, or in a
  parameter that the method does not change. A fluent builder of a package
  with `@method self with...()` setters gives these options to the stub that its documented method makes. This
  includes a builder that a static method of the project returns.
- The SDK does not support the cancellation type `Abandon` of an activity and the types `WaitCancellationRequested` and
  `Abandon` of a child workflow. The call raises the `MarshallerException` of the SDK in the workflow, and no operation
  starts.
- A method of an installed package with `@return ActivityProxy<T>` and `@template T` gives the stub of the class in
  its `class-string<T>` argument. The converter does not read the body of such a method.
- A `string` parameter of a method that gets a constant class name, for example `Payments::class`, keeps that name in
  the method. Then `Workflow::newActivityStub($class)` or a documented builder method in that method makes the stub of
  that class. When two calls give different names, the stub class is not constant and the converter refuses it.
- The result of an activity or a child workflow with no return type and no `#[ReturnType]`, and with no `results`, is a
  value that the model does not know. The workflow can return it, store it, give it to another operation or discard
  it. A condition and a `foreach` follow [Unknown conditions](#unknown-conditions). Another read of the value stops the conversion with the name of the operation and
  the action `Declare the return type of the operation, or give the option "results" for it.` A rule that compares
  such a result with a value stops with an error.
- `Workflow::upsertSearchAttributes()`, `Workflow::upsertTypedSearchAttributes()` and `Workflow::upsertMemo()` send a
  command with no answer. An empty array, or no typed update, sends no command. The converter refuses an array that the
  model does not know. A compatibility check compares these commands by kind and position, not by value.
- `Workflow::getInfo()->memo['key']`, `Workflow::getInfo()->searchAttributes['key']` and
  `Workflow::getInfo()->typedSearchAttributes->get($key)` give the last value that the run sets for a constant key, and
  `null` after the run removes it. The value at the start of the run is unknown, and `assumptions` names the place:
  `The tool does not know the value of <key> at the start of the run in <File>.php:<line>. It takes the result as a value
  that the model does not know.` A condition on such a read takes both branches, also when the run set the value.
- `Workflow::getInfo()->type->name` is the name of the workflow type. The other fields of `Workflow::getInfo()` are
  unknown. A condition gets the same answer at each read of a field that does not change during a run, and of a
  `Workflow::uuid()` value. `historyLength`, `historySize` and `shouldContinueAsNew` keep their answer until the end
  of the workflow task, and the next task gets a new answer. The first task of a run never has
  `shouldContinueAsNew`, because the history of the run is new.
  A task that reads such an answer more than 200 times stops with an error, because its loop has no end.
- `Workflow::getCurrentDetails()` gives the value of the last `Workflow::setCurrentDetails()` of the run, and `null`
  before it.
- A nullsafe method call `$x?->m()` on a variable or a property gives `null` when the value is `null`. Another value
  is evaluated one time.
- A nullsafe property read `$x?->p` gives `null` when `$x` is `null`. In a condition, `null` is `false`, as in PHP.
- A write in an argument of an own method, for example `$this->id($i++)` or `$this->take(array_shift($queue))`, changes the
  variable before the call and stays after it, as in PHP.
- A method call on a variable, a property or a result that is `null` raises the `Error` of PHP before the arguments run. In an
  await condition the check stops with an error for such a call.
- The converter refuses `new` of a project class with `__destruct()`, because the model does not count references.
- A closure, a workflow method or a handler that is not a generator can return the generator of an own method, for example
  `Workflow::async(fn() => $this->step())`. The coroutine then runs that generator, as the SDK does. The converter refuses such
  a `return` in a `try` statement, because the `try` does not cover the generator in PHP.
- `foreach` runs over the call of an own generator method when the body of that method has only local variables, `if`,
  `foreach`, `return` and `yield`. The model computes all the pairs before the loop. The converter refuses a method that calls
  code, reads a property, or has a `try`, a `throw`, a `while` or a `for`, because PHP runs it between the rounds of the loop.
- A `new` expression as the default value of a parameter makes a new object at each call.
- The converter refuses `$this` in a static closure. PHP raises an `Error` there.
- `match (true)` compares each arm with `===`, so an arm with the value `5` does not match. `switch (true)` compares with
  `==`, and the converter refuses a case that is not a bool.
- A `match` with no arm for its value raises the `UnhandledMatchError` of PHP. For an enum subject the message is a
  value that the model does not know, because the text differs between PHP versions.
- A text with an interpolated value that the model does not know, and the result of a method with a declared `int`,
  `string` or `bool` type that returns a value that the model does not know, is a value that the model does not know.
- `new DateTimeZone`, `new DateInterval` and `new DateTimeImmutable` give an object that the model does not know.
  PHP raises an exception for an incorrect text. `libraryCalls` names each constructor.
- A call of a method or a static method of a library class that the model does not convert can raise an exception, for
  example `$day->modify($text)`. `libraryCalls` names the call.
- A variable that holds objects of different classes, for example a variable that the workflow uses again for another
  result, allows a read of a property that each of the classes declares.
- An array literal with only text keys keeps the type of each key. A read with a constant text key gets the type of
  that key. A change of an element with an index makes the types of all keys one type again.
- The JSON converter of the SDK gives arrays, not objects, for the elements of an `array` property without
  `#[MarshalArray]`, also when a docblock names an element class. The converter refuses a property read on such an element.
- The converter reads the `psr-4`, `classmap` and `files` autoload entries of the project and of the installed packages.
  Then it reads the [files outside the autoload](usage.md#classes-outside-the-autoload).

## Failures of operations

An operation fails with a wrapper: `ActivityFailure`, `ChildWorkflowFailure` or `NexusOperationFailure`. `getPrevious()`
of the wrapper gives the cause. A local activity, a signal to another workflow and a cancellation of another workflow give
the cause without a wrapper. The options of a call decide the kind of the cause. Each kind has one of three classes:

- A **certain** kind can occur with these options. A violation that needs only certain kinds is `violated`.
- A **possible** kind needs one more thing that the code does not tell. A violation that needs it is `possible`, and the
  message names the kind and what it needs.
- An **impossible** kind never occurs with these options. The model does not use it.

`instanceof`, `$e::class`, `catch` of a cause without a wrapper or that the code throws again, and `getTimeoutType()` all use this rule. For
one kind, the first line of the table whose options agree with the call decides the class.

| Operation | Class of the cause | Options | The kind is | Proof |
|---|---|---|---|---|
| Activity | `ApplicationFailure`, `isNonRetryable()` is `true` | The implementation throws it | certain | history `a-application` |
| Activity | `ApplicationFailure`, `isNonRetryable()` is `true` | The tool reads the whole implementation, and it does not throw it | impossible | server `retry_policy.go` |
| Activity | `ApplicationFailure`, `isNonRetryable()` is `true` | other | possible, needs an implementation that throws it with nonRetryable | server `retry_policy.go` |
| Activity | `ApplicationFailure`, `isNonRetryable()` is `false` | `maximumAttempts` is above 0 | certain | history `a-plain`, `a-absent`, `a-exit`, `a-retry-twice` |
| Activity | `ApplicationFailure`, `isNonRetryable()` is `false` | ScheduleToClose is set | certain | history `r-window-ends` |
| Activity | `ApplicationFailure`, `isNonRetryable()` is `false` | `nonRetryableExceptions` names a class or a type that the implementation throws | certain | server `retry_policy.go` |
| Activity | `ApplicationFailure`, `isNonRetryable()` is `false` | `nonRetryableExceptions` is not empty | possible, needs an exception of nonRetryableExceptions | server `mutable_state_impl.go` |
| Activity | `ApplicationFailure`, `isNonRetryable()` is `false` | other | possible, needs a run timeout of the client | history `r-run-ends` |
| Activity | `TimeoutFailure`, type 1 | StartToClose is not set, or ScheduleToClose is not longer | impossible | history `r-start-over`, `r-start-equal`, `a-window-only-once` |
| Activity | `TimeoutFailure`, type 1 | `maximumAttempts` is not set | impossible | history `a-s2c-window`, `r-run-times-out` |
| Activity | `TimeoutFailure`, type 1 | `maximumAttempts` is 1, or ScheduleToClose is not set | certain | history `a-s2c-once`, `a-window-once`, `r-heartbeat-over`, `r-heartbeat-equal`, `r-heartbeat-beats`, `r-short-all` |
| Activity | `TimeoutFailure`, type 1 | other | possible, needs attempts that all end in the ScheduleToClose timeout | server `workflow/retry.go` |
| Activity | `TimeoutFailure`, type 2 | ScheduleToStart or ScheduleToClose is set | certain | history `a-queue-start`, `a-queue-window` |
| Activity | `TimeoutFailure`, type 2 | other | impossible | server `activity/validator.go` |
| Activity | `TimeoutFailure`, type 3 | `maximumAttempts` is 1, and ScheduleToClose is not set | impossible | history `r-run-once` |
| Activity | `TimeoutFailure`, type 3 | ScheduleToClose is not set | possible, needs a run timeout of the client | history `r-run-times-out` |
| Activity | `TimeoutFailure`, type 3 | ScheduleToStart or `maximumAttempts` is not set, or StartToClose is not set or not shorter than ScheduleToClose | certain | history `a-s2c-window`, `a-window-only-once`, `a-heartbeat-window`, `a-retry-window`, `r-start-over`, `r-start-equal`, `r-third` |
| Activity | `TimeoutFailure`, type 3 | `maximumAttempts` is 1, and ScheduleToStart plus StartToClose is shorter than ScheduleToClose | impossible | history `r-short-all` |
| Activity | `TimeoutFailure`, type 3 | other | possible, needs an attempt that starts late in the ScheduleToClose timeout | server `timer_queue_active_task_executor.go` |
| Activity | `TimeoutFailure`, type 4 | Heartbeat is not set, or StartToClose or ScheduleToClose is not longer | impossible | history `r-heartbeat-over`, `r-heartbeat-equal` |
| Activity | `TimeoutFailure`, type 4 | `maximumAttempts` is not set | impossible | history `a-heartbeat-window` |
| Activity | `TimeoutFailure`, type 4 | `maximumAttempts` is 1, or ScheduleToClose is not set | certain | history `a-heartbeat-once` |
| Activity | `TimeoutFailure`, type 4 | other | possible, needs attempts that all end in the ScheduleToClose timeout | server `workflow/retry.go` |
| Activity | `ServerFailure` | each | possible, needs a failure or a result above the size limit of the server | history `a-large` |
| Local activity | `ApplicationFailure`, `isNonRetryable()` is `true` | The implementation throws it | certain | history `l-application` |
| Local activity | `ApplicationFailure`, `isNonRetryable()` is `true` | The tool reads the whole implementation, and it does not throw it | impossible | Go SDK `internal_task_handlers.go` |
| Local activity | `ApplicationFailure`, `isNonRetryable()` is `true` | other | possible, needs an implementation that throws it with nonRetryable | Go SDK `internal_task_handlers.go` |
| Local activity | `ApplicationFailure`, `isNonRetryable()` is `false` | each | certain | history `l-plain` |
| Local activity | `TimeoutFailure`, type 1 | StartToClose is set, and ScheduleToClose is longer or not set | certain | history `l-s2c`, `l-both` |
| Local activity | `TimeoutFailure`, type 1 | other | impossible | history `l-window` |
| Local activity | `TimeoutFailure`, type 3 | ScheduleToClose is not set | impossible | history `l-s2c` |
| Local activity | `TimeoutFailure`, type 3 | StartToClose is not set, or is not shorter than ScheduleToClose | certain | history `l-window` |
| Local activity | `TimeoutFailure`, type 3 | other | possible, needs an attempt that starts late in the ScheduleToClose timeout | Go SDK `internal_task_pollers.go` |
| Local activity | `CanceledFailure` | each | possible, needs a local activity that throws it | history `l-canceled` |
| Child workflow | `ApplicationFailure`, `isNonRetryable()` is `false` | each | possible, needs a child workflow that ends with it | history `c-exists` |
| Child workflow | `ApplicationFailure`, `isNonRetryable()` is `true` | each | possible, needs a child workflow that ends with it | history `c-application` |
| Child workflow | `ActivityFailure` | each | possible, needs a child workflow that ends with it | history `c-activity` |
| Child workflow | `ChildWorkflowFailure` | each | possible, needs a child workflow that ends with it | history `c-child` |
| Child workflow | `NexusOperationFailure` | each | possible, needs a child workflow that ends with it | Go SDK `failure_converter.go` |
| Child workflow | `TimeoutFailure`, type 1 | WorkflowExecution is set | certain | history `c-whole-timeout` |
| Child workflow | `TimeoutFailure`, type 1 | WorkflowRun is set, and the retry options have no `maximumAttempts` | possible, needs an end of the retries of the child workflow | server `timer_queue_active_task_executor.go` |
| Child workflow | `TimeoutFailure`, type 1 | WorkflowRun is set | certain | history `c-run-timeout` |
| Child workflow | `TimeoutFailure`, type 1 | other | impossible | server `timer_queue_active_task_executor.go` |
| Child workflow | `TerminatedFailure` | each | certain | history `c-terminated-by-hand` |
| Child workflow | `CanceledFailure` | each | certain | history `c-cancelled-by-hand` |
| Nexus operation | `HandlerException` | each | certain | history `n-badRequest`, `n-operation` |
| Nexus operation | `ApplicationFailure`, `isNonRetryable()` is `false` | each | possible, needs a Nexus handler that gives it | Go SDK `failure_converter.go` |
| Nexus operation | `ApplicationFailure`, `isNonRetryable()` is `true` | each | possible, needs a Nexus handler that gives it | history `n-failed`, `n-async-fails` |
| Nexus operation | `TimeoutFailure`, type 1 | StartToClose is set, and ScheduleToClose is longer or not set | certain | history `n-async-timeout` |
| Nexus operation | `TimeoutFailure`, type 1 | other | impossible | history `n-retries` |
| Nexus operation | `TimeoutFailure`, type 2 | ScheduleToStart is set | possible, needs a server that gives it, and no history shows this | server `task_handler_helpers.go` |
| Nexus operation | `TimeoutFailure`, type 2 | other | impossible | history `n-async-timeout` |
| Nexus operation | `TimeoutFailure`, type 3 | ScheduleToClose is not set | impossible | history `n-async-timeout` |
| Nexus operation | `TimeoutFailure`, type 3 | ScheduleToStart plus StartToClose is shorter than ScheduleToClose | possible, needs a server that gives it, and no history shows this | server `task_handler_helpers.go` |
| Nexus operation | `TimeoutFailure`, type 3 | other | certain | history `n-retries` |
| Nexus operation | `TerminatedFailure` | each | possible, needs a Nexus handler that gives it | acceptance test `AsyncFailureTest` of the SDK |
| Nexus operation | `CanceledFailure` | each | possible, needs a Nexus handler that gives it | history `n-canceled` |
| Nexus operation | `ServerFailure` | each | possible, needs a server that gives it, and no history shows this | server `task_handler_helpers.go` |
| Signal or cancellation to another workflow | `ApplicationFailure`, `isNonRetryable()` is `false` | each | certain | Go SDK `failure_converter.go` |

"History" is a run of the PHP SDK on the server 1.32.2 with RoadRunner 3.3.2. The histories are in
`tests/histories/failures`. A test compares this table with the data in `src/api/kinds.rs`, and another test compares each
history with its line. Type 1 is start to close, type 2 is schedule to start, type 3 is schedule to close and type 4 is
heartbeat. StartToClose is the option of `withStartToCloseTimeout()`, and the other timeouts have the same form.

- Each call has the kinds of its own options, also when two calls start one operation.
- An option that is not constant can have each value. A kind that only some values permit is possible.
- The options do not name a run timeout that the client sets for the workflow. The model assumes that the client can set
  one. The kinds that need it are thus possible.
- When the option `failures` names the class, the class is certain. With `type` and `nonRetryable`, these values are certain
  too. When a call cannot give a named failure, but another call of the same operation can, this call does not get it.
- The failure `{}` of an activity is an assumption when no line of the table is certain for the options of the call. The
  activity then has no end of its retries, and the tool does not see an implementation that ends them. A violation that
  needs such a failure is `possible`. The message names the activity and what the failure needs. A failure with a message
  or a class in the option `failures` is not an assumption.
- The tool reads the implementations of an activity in the project. An implementation throws a final failure when it
  throws an `ApplicationFailure` with `nonRetryable`. A call that the tool cannot read, a `catch` that can take the
  failure and an activity without an implementation in the project leave the answer open. The message names the place.
- The server compares `nonRetryableExceptions` with the exact class name of the exception. The name of a parent class or
  of an interface does not end the retries.
- The code of the operation decides the value of `isNonRetryable()` and the cause of a cause. A violation that needs such a
  value is `possible`, when the option `failures` does not give the value.
- An activity that throws `TimeoutFailure`, `ServerFailure` or `TerminatedFailure` does not give this class to the
  workflow. The worker sends no answer, and the activity ends with a timeout. An activity that throws `CanceledFailure`
  without a request gives an `ApplicationFailure` with the type `wrapError`.
- The model assumes that a child workflow and a Nexus handler do not throw the cause of a failure again. Such a child can
  give a `TimeoutFailure` without a timeout. To check this case, name the class in the option `failures`.
- The kind of a failure is a choice only when the workflow code asks for it: with `instanceof`, `$e::class`, a getter in the
  table below, a second `getPrevious()`, or a `throw` of the cause. The model then takes one failure for each different
  answer. Code that asks nothing gets one failure, and the number of states stays the same. A getter with a result that is
  not known asks nothing: the result is not known for each kind.
- The cause of a cause has one level in the model: an `ApplicationFailure` with an `ApplicationFailure` or a
  `CanceledFailure`, a `TimeoutFailure` with an `ApplicationFailure` or a `TimeoutFailure`, and a `ServerFailure` or a
  `HandlerException` with an `ApplicationFailure`.
- Two reads of one failure always agree, because the failure keeps its kind.
- The message of a `possible` violation names the read, the reason and the option `failures`.

| Getter | Result in the model |
|---|---|
| `getTimeoutType()` | exact |
| `isNonRetryable()` | each value that the options permit |
| `getActivityType()`, `getWorkflowType()`, `getEndpoint()`, `getService()`, `getOperation()`, `getOperationToken()` | exact |
| `getActivityId()` | exact when the options give a constant ID, else not known |
| `getType()`, `getOriginalMessage()` | exact for a failure that the workflow makes, for the messages of the SDK and for the values of the option `failures`, else not known |
| `getDetails()`, `getLastHeartbeatDetails()`, `getNextRetryDelay()`, `getApplicationErrorCategory()`, `getRetryState()`, `getIdentity()`, `getExecution()`, `getNamespace()`, `getScheduledEventId()`, `getStartedEventId()`, `getInitiatedEventId()`, `getOriginalStackTrace()`, `hasOriginalStackTrace()` | not known. The outcomes name this in `assumptions` |

A getter that the class of the failure does not have gives the PHP error `Call to undefined method`.

A failure that the workflow code throws has these effects in the model and in the SDK:

| Place | Effect |
|---|---|
| The workflow method, a signal handler | The run fails. A `CanceledFailure` cancels the run |
| An update handler, also after a wait | The update fails. The run continues |
| An update validator | The server rejects the update. The run continues |
| A query | The query fails. The run does not change |

A class with its own constructor can change the message. The model knows the message only when the class is not an
`ApplicationFailure` and the constructor gives `$message` to `parent::__construct()`.

## Nexus operations

The model gives a Nexus operation these replies:

- An asynchronous start gives a handle with the token `token-<id>`. The result or the failure comes later.
- A synchronous start gives a handle with the token `null`. The result comes in the same workflow task.
- A failed start gives the start and the operation the same `NexusOperationFailure`. Its previous error is the
  failure from `failures`.

The option `cancellationType` sets the replies after a cancel:

| Cancellation type | Replies after a cancel |
|---|---|
| `Abandon` | No reply. The SDK rejects the operation at once. |
| `TryCancel` | A `CanceledFailure` at the start of the next workflow task. No result comes later. |
| `WaitRequested` | The result, the failure or a `CanceledFailure`, in a later workflow task. |
| `WaitCompleted`, `Unspecified` | The result, the failure or a failure with a `CanceledFailure` as its previous error, in a later workflow task. |

- A cancel in the workflow task that starts the operation gives a `CanceledFailure` at once, except for `Abandon`.
- With `Abandon`, a cancel before the start reply leaves `start()`, `execute()` and a call on a typed stub without a
  reply. The workflow waits until its timeout. A run on a Temporal server confirmed this. The timeouts of the operation
  do not end the wait.
- A call with `Abandon` in a cancelled scope throws a `CanceledFailure`, and the operation starts.
- The model does not show the RoadRunner error `undefined response`. It occurs when a cancel of the workflow and the
  completion of a Nexus operation come in one workflow task.

## API

The table comes from the units in `src/api/facade`. A test compares it with the units.

| Method | Model |
|---|---|
| `Workflow::newActivityStub()` | A stub for the activities of an interface. A call of a method starts an activity. |
| `Workflow::newUntypedActivityStub()` | A stub without an interface. `execute()` starts the activity that its first argument names. |
| `Workflow::executeActivity()` | Starts an activity. The world gives its results and its failures. |
| `Workflow::newChildWorkflowStub()` | A stub for one child workflow. A call of the workflow method starts the child. A call of a signal method sends a signal to it. |
| `Workflow::newUntypedChildWorkflowStub()` | A stub for one child workflow that the first argument names. |
| `Workflow::executeChildWorkflow()` | Starts a child workflow. The world gives its results and its failures. |
| `Workflow::newExternalWorkflowStub()` | A stub for another workflow. A call of a signal method sends a signal to it. |
| `Workflow::newUntypedExternalWorkflowStub()` | A stub for another workflow. `signal()` sends a signal to it and `cancel()` requests its cancellation. |
| `Workflow::newNexusServiceStub()` | A stub for the operations of a Nexus service. A call of a method starts an operation. |
| `Workflow::newUntypedNexusServiceStub()` | A stub without an interface. `execute()` and `start()` start the operation that the first argument names. |
| `Workflow::executeNexusOperation()` | Starts a Nexus operation. The world gives its results and its failures. |
| `Workflow::newContinueAsNewStub()` | A stub for the next run. A call of the workflow method ends the run as `Workflow::continueAsNew()` does. |
| `Workflow::continueAsNew()` | Ends the run with the status `continued`. |
| `Workflow::timer()` | An operation that the server ends. Timers with known durations end in the order of the server. |
| `Workflow::await()` | A promise that the workflow task resolves when one of the conditions is true or one of the promises is settled. |
| `Workflow::awaitWithTimeout()` | `await` and a timer. The result is `false` when the timer ends first. |
| `Workflow::async()` | Starts a coroutine in a new cancellation scope. |
| `Workflow::asyncDetached()` | Starts a coroutine in a new scope that a cancellation of the scope around it does not cancel. |
| `Workflow::runLocked()` | The model runs the method of the SDK: a coroutine waits for the mutex, runs the callback and releases the mutex. |
| `Workflow::sideEffect()` | The callback runs one time. A replay takes the recorded value. |
| `Workflow::uuid()` | A side effect. The model does not know the value. |
| `Workflow::uuid4()` | A side effect. The model does not know the value. |
| `Workflow::uuid7()` | A side effect. The model does not know the value. |
| `Workflow::getVersion()` | A new run gets the maximum version. The checks `StandardStarts_<name>` also use the minimum version. |
| `Workflow::registerSignal()` | The handler gets the signals of this name after the call, also the signals that wait for it. |
| `Workflow::registerQuery()` | The handler answers the queries of this name after the call. |
| `Workflow::registerUpdate()` | The handler gets the updates of this name after the call. |
| `Workflow::registerDynamicSignal()` | The handler gets each signal that has no handler of its name. |
| `Workflow::registerDynamicQuery()` | The handler answers each query that has no handler of its name. |
| `Workflow::registerDynamicUpdate()` | The handler gets each update that has no handler of its name. |
| `Workflow::upsertMemo()` | Sends a command with no answer. `Workflow::getInfo()->memo` gives the last value. |
| `Workflow::upsertSearchAttributes()` | Sends a command with no answer. `Workflow::getInfo()->searchAttributes` gives the last value. |
| `Workflow::upsertTypedSearchAttributes()` | Sends a command with no answer. `Workflow::getInfo()->typedSearchAttributes` gives the last value. |
| `Workflow::getCurrentDetails()` | The value of the last `Workflow::setCurrentDetails()` of the run, or `null`. |
| `Workflow::setCurrentDetails()` | Keeps the value for `Workflow::getCurrentDetails()`. It sends no command. |
| `Workflow::getInput()` | The arguments of the world. |
| `Workflow::getUpdateContext()` | `null` in the workflow method and in a signal handler. In an update handler the ID of the update is a value that the model does not know. |
| `Workflow::now()` | An object with the time of the workflow task. Each call in one frame gives the same object. |
| `Workflow::isReplaying()` | `false` in a check. `true` in `compatible`, `conform` and `replay`. |
| `Workflow::allHandlersFinished()` | `true` when no signal handler and no update handler runs. |
| `Workflow::getInstance()` | The object of the workflow class. |
| `Workflow::getCurrentContext()` | The context of the workflow. Its methods are the methods of `Workflow` with the same name. |
| `Workflow::getInfo()` | An object with values that the model does not know. The name of the workflow type, the memo and the search attributes can be known. |
| `Workflow::getLogger()` | A logger that does nothing. The model keeps the effects of the arguments of its calls. |
| `Workflow::getLastCompletionResult()` | A value that the model does not know. `assumptions` names the place. |
| `Workflow::getStackTrace()` | A value that the model does not know. `assumptions` names the place. |

## Limits

- The check covers only the environment in the options. A larger `batchSize` or `maxMessages` can show more errors.
- The model uses the default `true` of the SDK flag `cancelAbandonedChildWorkflows`: a child with
  `ParentClosePolicy::Abandon` obeys the cancellation of its scope. The value `false` is not in the model, and the option
  `flags` refuses the name.
- `maxOperations` stops an open run that starts more operations. Set it for a workflow with an endless loop.
  Invariants still apply at the stopping state. When the bound stops a run, each check without a violation is
  `undetermined`, see [Limits of a run](usage.md#limits-of-a-run). For `<rule>Reaches`, some run must reach the goal. The stopping state counts.
  For `leadsTo`, `<rule>Applies` needs a state where the condition holds before the bound stops the run.
  The bound counts a child workflow one time.
  The converter refuses `properties` together with `maxOperations`. Write a rule instead.
- A lost attempt is an attempt that ran and gave no reply. When the last attempt is lost, the activity fails with an
  `ActivityFailure` whose previous failure is a `TimeoutFailure` that the options permit, usually
  `activity StartToClose timeout`. A cancelled activity can
  also run: the option `lostAttempts` permits this attempt, also with a retry limit of 1. When the activity options contain
  `withRetryOptions(RetryOptions::new()->withMaximumAttempts(N))` with a constant `N > 0`, an activity loses at most
  `N` attempts. Each call uses the limit of its own stub: when two stubs call one activity type, each call has
  the limit of the stub that starts it. `N` can be a local variable or a constant that gets one constant value.
  When `N` is not constant, the call has no limit of its own: the check takes every count of lost attempts that
  `lostAttempts` permits, each of them can be the last attempt, and the outcomes name this in `assumptions`. Each such lost attempt is a
  [choice](#unknown-conditions), because the real limit can be 1. The converter refuses a variable that gets
  stubs with different retry limits. The attribute `#[MethodRetry]` of the activity method gives the limit when the stub
  does not set one, as in the SDK.
- A stub that a foreign builder makes has the options of a stub without retry options. The converter reads only a
  cancellation type that is an argument of the static builder method, and the option setters in a builder method
  with one `return` statement. It does not read a retry limit or a cancellation type that the builder sets in a
  different way.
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
- The model does not measure elapsed time. The order of open timers with known durations is the order of the server.
  - A timer that starts first fires first when its duration is not longer than the duration of the other timer.
  - Two timers of one workflow task: a timer that is shorter by one second or more fires first.
  - Other timers have no order: a shorter timer of a later workflow task, a timer that is shorter by less than one
    second in one task, and a timer with a duration that the model does not know (`Opaque`).
  - A timer has no order with an activity, a child workflow, a signal or an update. The timeouts of an activity do not
    change this.
  - `compatible` and `conform` use no order, because they ignore durations. A run of an earlier version can have open
    timers with other durations.

- A timer of zero duration ends in the same workflow task, and a timer of a negative duration fails at once.
  When the model does not know the duration (`Opaque`), the timer is an operation that a later
  workflow task answers.
- An interval can be a static property of a string type that no code changes. The model reads its default value as
  a text interval, for example `'4 hour'`.
- A timer with an unknown duration is a timer that runs. `assumptions` names it: `The tool does not know the duration of
  the timer in <File>.php:<line>. It assumes that the duration is not negative.`
- The SDK reads a negative integer interval in its own way: `Workflow::timer(-1)` sends `-90061` seconds. The model
  sends the same value for a constant. For a variable, the model takes the value as seconds. Thus the failure message
  of the model is different from the message of the SDK.

## Unknown conditions

When the model does not know the answer of a condition, it makes a choice: one run takes `true` and one run takes `false`.

- `&&`, `||`, `!`, `?:`, `??`, `match` and `switch` keep the order of PHP. An operand that PHP does not evaluate makes no choice.
- `=== null`, `!== null`, `is_null()` and `??` make no choice when the value has a native scalar type or the native type
  `array`, and this type has no `null`. A property that starts with `null` and gets such a value also makes no choice: the
  model reads the current value of the property, thus a write in a handler changes the answer after a `yield`. A nullable
  result, and a type that only a docblock gives, make a choice.
- A condition makes no choice when the value in the state is known. This applies to `true` and `false` tests, `is_null()`,
  `isset()`, `empty()`, `??`, `switch`, `match`, `foreach` and a comparison of two values. For example, a property has the known
  value `null` until a handler writes an unknown value.
- Each read of a condition makes a new choice. The model keeps the answer only when it can prove that the data are the same.
  Then the condition reads only local variables, properties of `$this` or of objects of the project, and elements with a
  constant key. Each value is a scalar, an array, or decoded data: a result or an argument. The condition calls only
  functions of PHP that have no effect. A verdict on two other conditions can come from a run that PHP cannot have.
- A write to a variable or to a property of the condition removes the answer, also a write in a handler or in another
  coroutine. The name of the property decides: a write to a property with the same name of another object also removes the
  answer. A call that gets an unknown object removes each answer that reads an unknown value that is not a scalar.
- A write to an unknown object, for example `$order->paid = true` or `$order['paid'] = true`, also removes these answers.
  `assumptions` names the write: the model assumes that the workflow did not make the object. The converter refuses the
  write when unknown code or an unknown array gets an object of the workflow. It also refuses a parameter by reference.
- The model stops a run at the third round of a loop in which the condition or the array is unknown. Rounds with a known
  answer do not count. In a `while (true)` or a `for (;;)`, an `if` with an unknown condition that ends with `break`,
  `return` or `throw` is also such a condition, when it is at the first level of the loop. A check that finds no
  violation or no run is then `undetermined`, and the message names the loop with the file and the line. `assumptions` names the bound. `audit` also names it in `Not covered`, for example
  `more than 2 rounds of the loop in Selling.php:20`.
- An unknown await condition makes a new choice after each write to a variable or to a property, also in the same workflow
  task. The SDK ends an await in its first test only for the value `true`, and later for each value that is true in PHP.
  Thus the first test of an untyped condition also makes the choice `<condition> === true`.
- A workflow task can make 16 choices. A task that needs more stops the check with an error.
- An unknown condition in a query gives a known result only when each answer gives the same result.
- An unknown condition in the callback of `then()`, `array_filter()` and `array_map()` takes both branches, for each item
  of the array. In an await condition, one choice gives the answer of the full condition. `array_filter()` and
  `array_map()` of an unknown array give an unknown array
  when the callback has no effect.
- A sort function on an unknown array gives an unknown array.
- A trace shows each choice as an event of the task that makes it:
  `{"event": "choice", "condition": "$price > 99.5", "file": "workflows/PriceWorkflow.php", "line": 18, "answer": true, "give": "the option \"results\": {\"price\": [<result>]}"}`.

When the run that a check finds makes a choice, the tool looks for a plan of events that gives the same defect for each
answer (see [decision 57](design.md#57-a-defect-that-each-answer-gives-is-certain)).

- With such a plan the verdict is `violated`, or `holds` for a check that looks for a run. The trace is the first run that
  the check found, with its answers. The message says that the defect does not depend on the data.
- Without such a plan the verdict is [`possible`](rules.md). This is also the verdict when the search stops with an error or
  uses more than 3 seconds of processor time, when each plan needs a third round of an unknown loop, and when it needs a
  kind of failure that the code does not tell.
- The search examines the states of a run. A rule about steps or about a full run, for example `step`, `eventually` and
  `leadsTo`, gets `violated` only from a run without a choice. For `StandardFinishes` the search also looks for a run
  that stands still.
