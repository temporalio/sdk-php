# AGENTS.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project

This repository is the Temporal PHP SDK (`temporal/sdk`, PHP >= 8.2).
The SDK has two parts. The Client part uses `ext-grpc`. The Worker part runs under RoadRunner.

## Commands

Setup:

```bash
composer install
composer run get:binaries     # downloads ./rr, ./temporal and ./temporal-test-server (see dload.xml)
```

Tests:

```bash
composer run test:unit            # tests/Unit (*TestCase.php)
composer run test:func            # tests/Functional, uses the Java time-skipping test server
composer run test:func-timeskip   # the time-skipping subset of tests/Functional
composer run test:arch            # tests/Arch
composer run test:accept          # tests/Acceptance, uses the Temporal dev server
composer run test:accept-fast     # Acceptance without the slow tests
composer run test:accept-slow     # only the slow Acceptance tests
```

One test:

```bash
vendor/bin/phpunit --testsuite=Unit --filter=MyTestCase
vendor/bin/phpunit tests/Acceptance/Harness/Activity/BasicTest.php
```

`tests/bootstrap.php` finds the suite from `--testsuite`, from the namespace in `--filter`, or from the file path.
Then it includes `tests/<Suite>/bootstrap.php`. If it cannot find the suite, it does not start a server.
The Functional and Acceptance suites start the Temporal server and RoadRunner themselves. Do not start them manually.

Quality:

```bash
composer run cs:diff          # dry run
composer run cs:fix
composer run psalm
composer run psalm:baseline
```

`php-cs-fixer` and Psalm include only `src` and `testing/src`. The `tests` directory is not in their scope.

Code generation:

```bash
make generate-client          # regenerates the gRPC clients in src/Client/GRPC
```

Change `resources/scripts/generate-client.php`, not the generated clients.
The Temporal API classes come from the `roadrunner/api-dto` package.
`testing/scripts/generate-proto.php` generates only the test service classes in `testing/api`.

## Architecture

### Namespaces

- `Temporal\` is in `src`. `Temporal\Internal\` is not public API.
- `Temporal\Testing\` is in `testing/src`. It is the public test framework that ships with the package.
- `src/Workflow.php` and `src/Activity.php` are static facades over the current context.

### Worker side

RoadRunner (Go) holds the connection to the Temporal server. PHP gets command batches from RoadRunner.

- `WorkerFactory::run()` reads a batch from `HostConnectionInterface` and decodes it with a codec (`JsonCodec` or `ProtoCodec`, selected by `RR_CODEC`).
- A `ServerResponseInterface` command goes to `Internal\Transport\Client`. It resolves the promise of an earlier outbound request.
- A request goes to `Internal\Transport\Server`. The `taskQueue` header selects the `Worker`. A request without the header goes to the factory router.
- `Worker::createRouter()` maps the command name to a route in `Internal\Transport\Router` (`StartWorkflow`, `InvokeSignal`, `InvokeActivity`, and others).
- After each batch, `WorkerFactory::tick()` emits the loop events in the order signal, callback, query, tick, finally. Then the codec encodes the response queue.
- Workflow code sends outbound requests (`Internal\Transport\Request\*`) through `Client::request`. The requests go out in the batch response.
- `Internal\ServiceContainer` holds the services of one worker: prototype collections, declaration readers, running processes, data converter, interceptors.
- `Internal\Declaration` reads attributes into prototypes (`Reader`), then makes instances (`Instantiator`) and dispatches handlers (`Dispatcher`).
- `Internal\Workflow\Process` runs a workflow as a coroutine with cancellation scopes.

### Client side

`Client\WorkflowClient`, `ScheduleClient` and `ActivityClient` call the generated gRPC clients in `Client\GRPC`.
Typed stubs are proxies that the SDK builds from the workflow interface.

### Extension points

- Interceptors are in `src/Interceptor`. A `PipelineProvider` builds a pipeline for each interceptor interface.
- Plugins are in `src/Plugin`. A plugin can configure the connection, the clients, the worker factory and each worker.
- `Worker\FeatureFlags` holds static flags that change the SDK behavior.

## Tests

- `tests/Unit` uses no server. Class names end with `TestCase`.
- `tests/Functional` uses one RoadRunner worker (`tests/Functional/worker.php`) and the fixtures in `tests/Fixtures/src`.
- `tests/Acceptance` keeps the workflow, the activity and the test in one file. The file namespace isolates each feature.
  - `Harness` mirrors the scenarios of the `temporalio/features` repository. `Extra` holds the PHP-specific scenarios.
  - `ExecutionStartedSubscriber` starts Temporal and RoadRunner, and `RuntimeBuilder` finds the classes by attribute.
  - A test method gets its arguments by injection. `#[Stub('WorkflowType')]` starts a workflow and gives the stub.
- `phpunit.xml.dist` lists the slow Acceptance tests and the time-skipping Functional tests by file. Add a new slow test to both lists.
- `phpunit.xml.dist` fails a run on a deprecation.
- `tests/Arch/ArchTest.php` fails when `dump`, `trap`, `tr`, `td` or `var_dump` is in code outside `tests` and `vendor`.
- Composer applies the patches in `patches/` to PHPUnit.
