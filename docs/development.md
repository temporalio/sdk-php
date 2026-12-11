# Development

## Components

The SDK works together with components that are not in this repository.

- **RoadRunner** (`rr`, Go) starts and supervises the PHP worker processes. `composer run get:binaries` downloads it (see `dload.xml`).
- **The Temporal plugin of RoadRunner** (`temporalio/roadrunner-temporal`, Go) is part of the `rr` binary. It uses `go.temporal.io/sdk` to connect to the Temporal server, poll the task queues and execute the commands that PHP sends.
- **`roadrunner/api-dto`** contains the generated protobuf classes:
  - `Temporal\Api\*` are the Temporal API messages and the gRPC service stubs.
  - `RoadRunner\Temporal\DTO\V1\*` are the messages between the SDK and RoadRunner.

  The source is `roadrunner-php/roadrunner-api-dto`. Make a change to these classes in that repository, not in `vendor`.
- **PHP extensions.** The Client needs `ext-grpc`. `ext-protobuf` is optional and makes serialization faster. Without it, `google/protobuf` uses its PHP implementation.
- **Test servers.** The Acceptance suite uses the `temporal` CLI dev server. The Functional suite uses `temporal-test-server` from `temporalio/sdk-java`, which supports time skipping.

## Namespaces

- `Temporal\` is in `src`. `Temporal\Internal\` is not public API.
- `Temporal\Testing\` is in `testing/src`. It is the public test framework that ships with the package: `TestService`, `WorkerFactory`, `WorkerMock`, `ActivityMocker`, time skipping.
- `testing/api` contains the generated test service classes.
- `Temporal\Workflow` and `Temporal\Activity` are static facades. They extend `Internal\Support\Facade` and call the methods of the current context. The SDK sets the current context with `Facade::setCurrentContext()` before it calls workflow or activity code.

## Worker and RoadRunner

RoadRunner starts each PHP worker process with `RR_MODE=temporal` and `RR_CODEC=protobuf`.
The workflow pool has one PHP process. All workflows of this process run in it as coroutines.
The activity pool has the number of processes from the `temporal.activities` section of the RoadRunner config.

The PHP process uses two Goridge channels:

- **Relay** (`RR_RELAY`, pipes by default). `Worker\Transport\RoadRunner` gets command batches from RoadRunner and sends the responses. The payload body is the batch. The payload header is JSON.
- **RPC** (`RR_RPC`, JSON codec). `Worker\Transport\Goridge` calls the `temporal.*` methods of the Go plugin, for example `temporal.RecordActivityHeartbeat` and `temporal.UpdateAPIKey`.

The codec of the batch body:

- With `RR_CODEC=protobuf`, `ProtoCodec` reads and writes a `RoadRunner\Temporal\DTO\V1\Frame` with a list of `Message`.
- With another value or without `RR_CODEC`, `JsonCodec` reads and writes a JSON array of commands.
- In both codecs, `payloads`, `header` and `failure` are serialized Temporal API messages (`Payloads`, `Header`, `Failure`). `JsonCodec` encodes them in base64.
- The `options` of a command are JSON. The `Marshaller` makes them from the option DTOs with the `#[Marshal]` attributes, for example `#[Marshal(name: 'WorkflowID')]`.

One batch goes through these steps:

1. `WorkerFactory::run()` reads a batch from `HostConnectionInterface` and decodes it with the codec.
2. A `ServerResponseInterface` command goes to `Internal\Transport\Client`. It resolves the promise of an earlier outbound request.
3. A request goes to `Internal\Transport\Server`. The `taskQueue` header selects the `Worker`. A request without the header goes to the factory router.
4. `Worker::createRouter()` maps the command name to a route in `Internal\Transport\Router` (`StartWorkflow`, `InvokeSignal`, `InvokeActivity`, and others).
5. `WorkerFactory::tick()` emits the loop events in the order signal, callback, query, tick, finally.
6. The codec encodes the response queue, and `WorkerFactory::run()` sends it to RoadRunner.

Workflow code sends outbound requests (`Internal\Transport\Request\*`) through `Internal\Transport\Client::request()`. The requests go out in the batch response. The Go plugin executes them with the Go SDK and sends back the result as a response.

Other parts of the worker:

- `Internal\ServiceContainer` holds the services of one worker: prototype collections, declaration readers, active processes, data converter, interceptors.
- `Internal\Declaration` reads attributes into prototypes (`Reader`), then makes instances (`Instantiator`) and dispatches handlers (`Dispatcher`).
- `Internal\Workflow\Process` runs a workflow as a coroutine with cancellation scopes.

## Client and gRPC

- `WorkflowClient`, `ScheduleClient` and `ActivityClient` call the Temporal server directly over gRPC through `Client\GRPC\ServiceClient`. These calls do not go through RoadRunner.
- `ServiceClient`, `OperatorClient` and `CloudClient` are generated from the gRPC stubs in `roadrunner/api-dto`.
- `ServiceClient::create()` makes an insecure connection. `ServiceClient::createSSL()` makes a TLS connection. `withAuthKey()` adds the `Authorization: Bearer` metadata.
- `ContextInterface` holds the deadline, the metadata and the retry options of a call.
- `BaseClient` retries the retryable status codes with `RpcRetryOptions`. It converts `DEADLINE_EXCEEDED` to `TimeoutException` and `CANCELLED` to `CanceledException`.
- `withInterceptorPipeline()` sends each call through a `GrpcClientInterceptor` pipeline.
- A worker sends activity heartbeats through the RoadRunner RPC, not through gRPC.

## Data conversion

- Workflow and activity arguments and results go through `DataConverterInterface` as `ValuesInterface`.
- `DataConverter::createDefault()` tries the converters in this order: `NullConverter`, `BinaryConverter`, `ProtoJsonConverter`, `ProtoConverter`, `JsonConverter`.

## Extension points

- Interceptors are in `src/Interceptor`. There is one interface for each call group: workflow client, workflow inbound, workflow outbound, activity inbound, activity client, gRPC client. A `PipelineProvider` (`SimplePipelineProvider`) builds a pipeline for each interface.
- Plugins are in `src/Plugin`. `PluginRegistry` holds them. A plugin implements one or more of `ConnectionPluginInterface`, `ClientPluginInterface`, `ScheduleClientPluginInterface` and `WorkerPluginInterface`. `TemporalPluginInterface` combines all four.
- `Worker\FeatureFlags` holds static flags that change the SDK behavior. Set the flags before the SDK classes are initialized.

## Rules

- Put a behavior change that can affect existing workflows behind a flag in `Worker\FeatureFlags`.
- A change to the command names, the command options or the message format needs the same change in `temporalio/roadrunner-temporal`.
