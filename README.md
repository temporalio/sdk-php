![Temporal PHP SDK](https://raw.githubusercontent.com/temporalio/assets/main/files/w/php.png)

# Temporal PHP SDK

Temporal is a distributed, scalable, durable, and highly available orchestration
engine used to execute asynchronous long-running business logic in a scalable
and resilient way.

Temporal PHP SDK is the framework for authoring [Workflows](https://docs.temporal.io/workflows) and [Activities](https://docs.temporal.io/activities) using PHP language.

**Table of contents:**
- [Get starting](#get-starting)
  - [Installation](#installation)
  - [Usage](#usage)
- [Testing](#testing)
- [Dev environment](#dev-environment)
  - [Temporal CLI](#temporal-cli)
  - [Buggregator](#buggregator)
- [Resources](#resources)
- [License](#license)

## Get starting

### Installation

Install the SDK using Composer:

```bash
composer require temporal/sdk
```

[![PHP](https://img.shields.io/packagist/php-v/temporal/sdk.svg?style=flat-square&logo=php)](https://packagist.org/packages/temporal/sdk)
[![Stable Release](https://poser.pugx.org/temporal/sdk/version?style=flat-square)](https://packagist.org/packages/temporal/sdk)
[![Total DLoads](https://img.shields.io/packagist/dt/temporal/sdk.svg?style=flat-square)](https://packagist.org/packages/temporal/sdk/stats)
[![License](https://img.shields.io/packagist/l/temporal/sdk.svg?style=flat-square)](LICENSE.md)

The SDK includes two main components: [Clients](https://docs.temporal.io/develop/php/temporal-clients) and Workers.  
The Clients component is used to start, schedule, and manage Workflows;
the Workers component is used to execute Workflows and Activities.

The Clients component requires the [`grpc`](https://pecl.php.net/package/grpc) extension,
and the Workers component requires [RoadRunner](https://roadrunner.dev).
It's recommended to use both components with the [`protobuf`](https://pecl.php.net/package/protobuf) extension
in production to improve performance.

|              | Client      | Worker      |
|--------------|-------------|-------------|
| RoadRunner   | —           | required    |
| ext-grpc     | required    | —           |
| ext-protobuf | recommended | recommended |

To download RoadRunner, you can use the following command:

```bash
./vendor/bin/rr get
```

### Usage

If you are using [Spiral](https://github.com/spiral/framework),
follow the [instructions in the documentation](https://spiral.dev/docs/temporal-configuration/).

If you are using the SDK without integrations, the following sections of the documentation may be helpful:
- [How to run Worker Processes](https://docs.temporal.io/develop/php/core-application#run-a-dev-worker)
- [How to develop a basic Workflow](https://docs.temporal.io/develop/php/core-application#develop-workflows)
- [How to connect a Temporal Client to a Temporal Service](https://docs.temporal.io/develop/php/temporal-clients#connect-to-a-dev-cluster)
- [How to start a Workflow Execution](https://docs.temporal.io/develop/php/temporal-clients#start-workflow-execution)

Administrative operator APIs are available through [`Temporal\Client\GRPC\OperatorClient`](https://php.temporal.io/):

```php
use Temporal\Api\Operatorservice\V1\DeleteNamespaceRequest;
use Temporal\Client\GRPC\OperatorClient;

$operatorClient = OperatorClient::create('127.0.0.1:7233');
$response = $operatorClient->DeleteNamespace(
    (new DeleteNamespaceRequest())->setNamespace('example-namespace'),
);
```

> [!NOTE]
> Check out [the repository with examples](https://github.com/temporalio/samples-php) of using the PHP SDK.

> [!WARNING]
> Since version [`2.11.0`](https://github.com/temporalio/sdk-php/releases/tag/v2.11.0),
> [feature flags](https://github.com/temporalio/sdk-php/blob/master/src/Worker/FeatureFlags.php) were introduced
> that change the behavior of the entire PHP worker.  
> It's recommended to disable deprecated behavior.

### Upgrade from `yield` to Fibers

Workflow code runs in PHP Fibers. Workflow code does not use `yield`.
A sync API suspends the workflow and returns the result. Remove `yield` from the workflow code.

A plain sync call runs in sequence. The second activity starts only after the first activity completes:

```php
$first = $this->activity->first();
$second = $this->activity->second();
```

For parallel work, use `Workflow::async()` and `Workflow::all()`:

```php
[$first, $second] = Workflow::all([
    Workflow::async(fn() => $this->activity->first()),
    Workflow::async(fn() => $this->activity->second()),
]);
```

These APIs do not wait. They return a scope or a promise:

- `Workflow::async()`, `Workflow::asyncDetached()`, `Workflow::runLockedAsync()` and `Saga::compensateAsync()` return a `CancellationScopeInterface`.
- `Mutex::lockAsync()` returns a promise.
- The `*Async()` methods of the stubs return a promise:
  `ActivityStubInterface::executeAsync()`,
  `ChildWorkflowStubInterface::executeAsync()`, `startAsync()`, `getExecutionAsync()`, `getResultAsync()`, `signalAsync()`,
  `ExternalWorkflowStubInterface::signalAsync()`, `cancelAsync()`,
  `NexusServiceStubInterface::executeAsync()`, `startAsync()` and `NexusOperationHandle::getResultAsync()`.
- The methods of `WorkflowContextInterface` that wait return promises, for example `timer()`, `sideEffect()`, `getVersion()` and `await()`. The `Temporal\Workflow` facade waits for them.

To wait for a scope or a promise, use `Workflow::await()` or `$scope->await()`.
`Workflow::runLocked()` waits and returns the result of the callable. `Saga::compensate()` waits until the compensations complete.
These methods returned a promise before and now wait: `ChildWorkflowStubInterface::getExecution()`, `Mutex::lock()`, `NexusServiceStubInterface::start()` and `execute()`, `NexusOperationHandle::getResult()` and `ActivityStubInterface::execute()`. Code that calls them sends its commands at a different time.

#### Migration rules

Replace `yield $this->helper()` with `Workflow::async(fn() => $this->helper())->await()` when the command order must stay the same as before.
A plain call of the helper sends the commands of other scopes in a different order:

```php
// Before
$result = yield $this->helper();

// After
$result = Workflow::async(fn() => $this->helper())->await();
```

For parallel activities, `executeAsync()` and `Workflow::all()` give the same commands as before.
`Workflow::all([Workflow::async(...)])` adds one loop step for each scope:

```php
// Before
[$first, $second] = yield Promise::all([
    $this->activity->first(),
    $this->activity->second(),
]);

// After
$stub = Workflow::newUntypedActivityStub($options);
[$first, $second] = Workflow::all([
    $stub->executeAsync('First'),
    $stub->executeAsync('Second'),
]);
```

The typed proxies of child workflows, external workflows and activities wait for the result.
To send a signal without a wait, or to start a child workflow and then signal it,
use `startAsync()`, `executeAsync()` or `signalAsync()` of an untyped stub, or put the call in `Workflow::async()`:

```php
// Before
$ext->ping(1);
$result = $child->run();
yield $child->unblock('unblock');
return yield $result;

// After
Workflow::async(fn() => $ext->ping(1));
$result = Workflow::async(fn() => $child->run());
$child->unblock('unblock');
return $result->await();
```

If a `Workflow::runLocked()` callable returned a promise before, return the promise of `executeAsync()`.
The callable runs in a nested scope. The outer scope waits for a returned promise, as before. A wait inside the callable adds one loop step.
A callable that returns without a wait unlocks the mutex at once, as a plain callable on master. A migrated generator callable that returned before its first `yield` unlocked one loop step later:

```php
// Before
yield Workflow::runLocked($mutex, fn() => $this->activity->first());

// After
$stub = Workflow::newUntypedActivityStub($options);
Workflow::runLocked($mutex, fn() => $stub->executeAsync('First'));
```

Do not give the results of sync calls to `Promise::all()`, `Promise::any()` or `Promise::race()`.
The calls run in sequence before the combinator starts. Put each call in `Workflow::async()` and use `Workflow::all()`, `Workflow::any()` or `Workflow::race()`:

```php
// Before
$winner = yield Promise::race([$this->activity->first(), $this->activity->second()]);

// After
$winner = Workflow::race([
    Workflow::async(fn() => $this->activity->first()),
    Workflow::async(fn() => $this->activity->second()),
]);
```

A typed Nexus stub waits for the result, and `Workflow::async()` around it adds one loop step: to keep the winner of a race with an untyped `executeAsync()`, use `executeAsync()` of an untyped stub for each operation.

Replace `yield $scope` with `$scope->await()`:

```php
// Before
$result = yield $scope;

// After
$result = $scope->await();
```

A generator helper that you call without `yield` does not run. Remove its `\Generator` return type and its `yield` keywords:

```php
// Before
private function helper(): \Generator
{
    return yield $this->activity->first();
}

// After
private function helper(): string
{
    return $this->activity->first();
}
```

Set `FeatureFlags::$allowBlockingPromiseCallbacks = true` to call an API that waits in a `then()`, `catch()` or `finally()` callback of a promise that the SDK returns, a `Promise::map()` mapper or a `Promise::reduce()` reducer.
With the flag off, such a call fails the workflow task with a message that names the flag.

The flag brings these differences:

- The callback runs in its own Fiber, not on the main stack of the worker.
- A library promise that adopts a promise of the SDK does not pass `cancel()` to it: `Deferred::resolve()`, a library `then()` callback that returns a promise of the SDK, and `React\Promise\all()`.

The callback runs in the cancellation scope that settles the promise. The scope that calls `then()` only owns the callback for the eviction of the workflow.

A callback of a promise that you make with the library, for example your own `Deferred` or `new Promise()`, must not call an API that waits, with the flag on or off. The SDK cannot see this call.

A `scoped` OpenTelemetry span in `handleUpdate` stays active while the fiber of the update is suspended.
In `handleUpdate`, the code after `$next()` runs after the update body, as for a plain handler on master. A migrated generator handler gets the other order.
Before its first suspension, a migrated generator handler treats errors as a plain handler on master: a signal or update handler skips an `InvalidArgumentException`, and a `TypeError` or `ReflectionException` from a workflow method is wrapped. Set `FeatureFlags::$keepHandlerBodyErrors` to keep these errors.

A suspended Fiber uses about 17 KB of heap and 33 KB of RSS. A suspended generator uses about 0.8 KB.
After a burst, the worker keeps up to 1024 idle fibers: about 17 MB of heap and 33 MB of RSS.
Set `memory_limit` and the workflow cache size (`temporal.cache_size` in the RoadRunner config) to match.

## Testing

The PHP SDK includes a toolkit for testing Workflows.
There is [documentation](https://docs.temporal.io/develop/php/testing-suite) and [dev guide](testing/README.md) on how to test a Workflow using Activity mocking.

To ensure the determinism of a Workflow,
you can also use the [Replay API in tests](https://docs.temporal.io/develop/php/testing-suite#replay).

## Dev environment

Some recommendations for setting up a development environment:

### Temporal CLI

The [Temporal CLI](https://docs.temporal.io/cli) provides direct access to a Temporal Service via the terminal.
You can use it to start, stop, inspect and operate on Workflows and Activities,
and perform administrative tasks such as Namespace, Schedule, and Task Queue management.
The Temporal CLI also includes an embedded Temporal Service suitable for use in development and CI/CD.
It includes the Temporal Server, SQLite persistence, and the Temporal Web UI.

Run the following command to start the Temporal Service in development mode:

```bash
temporal server start-dev --log-level error
```

Experimental features:
- Add flags `--dynamic-config-value frontend.enableUpdateWorkflowExecution=true --dynamic-config-value frontend.enableUpdateWorkflowExecutionAsyncAccepted=true`
to enable the [Workflow Update feature](https://docs.temporal.io/encyclopedia/workflow-message-passing#sending-updates).
- Add flag `--dynamic-config-value frontend.enableExecuteMultiOperation=true` to enable [`updateWithStart()` feature](https://php.temporal.io/classes/Temporal-Client-WorkflowClient.html#method_updateWithStart).
- Add flag `--dynamic-config-value system.enableEagerWorkflowStart=true` to enable the [Eager Workflow Start feature](https://docs.temporal.io/develop/advanced-start-options#eager-start).

### Buggregator

During development, you might need to dump a variable, throw an error trace, or simply look at the call stack.
Since Workflows and Activities run in RoadRunner workers, you cannot use `var_dump`,
`print_r`, `echo`, and other functions that output data to STDOUT.

Instead, use [Buggregator](https://buggregator.dev) along with [Trap](https://github.com/buggregator/trap).
In this case, dumps, traces, and logs will be sent via socket to your local Buggregator server,
where you can view them in a convenient web interface.

> [!TIP]
> Trap is a wrapper around `symfony/var-dumper`, providing additional debugging capabilities.
> Moreover, Trap patches var-dumper for outputting protobuf structures, which is very handy when working with Temporal.

To run Buggregator in Docker, execute the command below
and follow the [instructions](https://docs.buggregator.dev/config/var-dumper.html#configuration):

```bash
docker run --rm -p 8000:8000 -p 1025:1025 -p 9912:9912 -p 9913:9913 ghcr.io/buggregator/server:latest
```

If you are not using Docker or running PHP code outside a container, you can use Trap as a compact server:

```bash
./vendor/bin/trap --ui=8000
```

Now use the `trap()`, `tr()`, or `dump()` functions to output data to Buggregator.
Web UI will be available at `http://localhost:8000`.

### IDE Plugin

For advanced autocomplete while coding in PHPStorm, use [Meta Storm plugin](https://github.com/xepozz/meta-storm-idea-plugin).
The plugin provides better autocomplete and links Workflow and Activity when writing and debugging code.

### AI Agent Skills

The SDK declares the [Temporal developer skill](https://github.com/temporalio/skill-temporal-developer) for AI coding agents.
Install the [`llm/skills`](https://github.com/roxblnfk/skills) Composer plugin,
and it copies the skill into `.agents/skills/` on each `composer install` and `composer update`:

```bash
composer require --dev llm/skills
```

## Contibuting

We'd love your help improving the Temporal PHP SDK. Please review our [contribution guidelines](./CONTRIBUTING.md).

## Resources

Read the docs  
[![Temporal Documentation](https://img.shields.io/static/v1?style=flat-square&label=&message=Documentation&logo=Temporal&color=7744ee)](https://docs.temporal.io/)
[![PHP SDK Documentation](https://img.shields.io/static/v1?style=flat-square&label=PHP+SDK&message=Dev+guide&logo=Temporal&color=7766ee)](https://docs.temporal.io/develop/php)
[![PHP SDK API](https://img.shields.io/static/v1?style=flat-square&label=PHP+SDK&message=API&logo=PHP&color=447723&logoColor=aa88ff)](https://php.temporal.io/)

Ask a question  
[![Github issues](https://img.shields.io/static/v1?style=flat-square&label=&message=Issues&logo=Github&color=202020)](https://github.com/temporalio/sdk-php/issues)
[![Slack](https://img.shields.io/static/v1?style=flat-square&label=&message=Slack&logo=Slack&color=cc4444)](https://t.mp/slack)
[![Forum](https://img.shields.io/static/v1?style=flat-square&label=&message=Forum&logo=Discourse&color=4477ee)](https://community.temporal.io/tag/php-sdk)
[![Discord](https://img.shields.io/static/v1?style=flat-square&label=&message=Discord&logo=Discord&color=333333)](https://discord.gg/FwmDtGQe55)

Stay tuned  
[![Read Blog](https://img.shields.io/static/v1?style=flat-square&label=&message=Read+the+Blog&logo=Temporal&color=312f2b)](https://temporal.io/blog)
[![Temporal YT Channel](https://img.shields.io/static/v1?style=flat-square&label=&message=Watch+on+Youtube&logo=youtube&color=b9002a)](https://www.youtube.com/temporalio)
[![X](https://img.shields.io/badge/-Follow-black?style=flat-square&logo=X)](https://x.com/temporalio)

Additionally  
[![Temporal community](https://img.shields.io/static/v1?style=flat-square&label=&message=Community&color=ff6644&logo=data:image/svg%2bxml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSI5NyIgaGVpZ2h0PSI3NiI+PHBhdGggZD0iTTQyLjc0MDMgMTYuNTYyMkM0My43MjA0IDE3LjI3NzUgNDcuNjY3MyAyMC40Mjk3IDQ4LjY0NzQgMjEuMTk3OUM0OS42Mjc1IDIwLjM3NjcgNTMuNTc0NCAxNy4yNzc1IDU0LjU1NDUgMTYuNTYyMkM3NC41Mjc0IDEuNjIyMjggOTAuNTAwNSAtMi44MDE0MiA5NC45NTA3IDEuNjQ4NzhDOTkuNDAwOSA2LjA5ODk4IDk1LjAwMzcgMjIuMDQ1NSA4MC4wMzcyIDQyLjA0NUM3OS4zMjIgNDMuMDI1MSA3Ni4xNjk4IDQ2Ljk3MiA3NS40MDE2IDQ3Ljk1MjFDNzEuNjY2NiA1Mi40ODE3IDY3LjQ4MTMgNTcuMTk2OCA2Mi42ODY3IDYxLjk5MTRDNTcuODkyMSA2Ni43ODYgNTMuMjMgNzAuOTcxMyA0OC42NDc0IDc0LjcwNjNDNDQuMTE3NyA3MC45NzEzIDM5LjQwMjYgNjYuNzg2IDM0LjYwOCA2MS45OTE0QzI5LjgxMzUgNTcuMTk2OCAyNS42MjgyIDUyLjUzNDcgMjEuODkzMiA0Ny45NTIxQzIxLjA3MiA0Ni45NzIgMTcuOTcyOCA0My4wMjUxIDE3LjI1NzYgNDIuMDQ1QzIuMzE3NiAyMi4wNzIgLTIuMTA2MTEgNi4wOTg5OSAyLjM0NDA5IDEuNjQ4NzlDNi43OTQyOSAtMi44MDE0MSAyMi43NjczIDEuNjIyMjcgNDIuNzQwMyAxNi41NjIyWiIgZmlsbD0iI2ZmZiIvPjwvc3ZnPg==)](https://temporal.io/community)
[![Awesome Temporal](https://img.shields.io/static/v1?style=flat-square&label=&message=Awesome+Temporal&logo=Awesome-Lists&color=4b4567)](https://github.com/temporalio/awesome-temporal)


## License

Temporal PHP SDK is open-sourced software licensed under the [MIT license](https://opensource.org/licenses/MIT).

[![FOSSA Status](https://app.fossa.com/api/projects/git%2Bgithub.com%2Ftemporalio%2Fsdk-php.svg?type=large)](https://app.fossa.com/projects/git%2Bgithub.com%2Ftemporalio%2Fsdk-php?ref=badge_large)
