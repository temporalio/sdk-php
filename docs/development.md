# Development

## Components

The SDK uses these components from other repositories.

- **RoadRunner** (`rr`, Go) starts and supervises the PHP worker processes. `composer run get:binaries` downloads it (see `dload.xml`).
- **The Temporal plugin of RoadRunner** (`temporalio/roadrunner-temporal`, Go) is part of the `rr` binary. It uses `go.temporal.io/sdk`. It connects to the Temporal server and polls the task queues. It executes the commands from PHP.
- **`roadrunner/api-dto`** contains the generated protobuf classes:
  - `Temporal\Api\*` are the Temporal API messages and the gRPC service stubs.
  - `RoadRunner\Temporal\DTO\V1\*` are the messages between the SDK and RoadRunner.

  The source is `roadrunner-php/roadrunner-api-dto`.
- **PHP extensions.** The Client needs `ext-grpc`. `ext-protobuf` is optional and makes serialization faster. Without it, `google/protobuf` uses its PHP implementation.
- **Test servers.** The Acceptance suite uses the `temporal` CLI dev server. The Functional suite uses `temporal-test-server` from `temporalio/sdk-java`. This server supports time skipping.

## Related repositories

- **`temporalio/sdk-php-interceptors-opentelemetry`** is the `temporal/open-telemetry-interceptors` package. It adds OpenTelemetry tracing to the SDK through the interceptors.
- **`temporalio/samples-php`** contains the samples of the SDK. Each sample is in `app/src/<Sample>`.
- **`temporalio/features`** contains the behavior tests for all Temporal SDKs. A PHP test is in `features/<group>/<name>/feature.php`. The PHP harness is in `harness/php`.

## Namespaces

- `Temporal\` is in `src`. `Temporal\Internal\` is not public API.
- `Temporal\Testing\` is in `testing/src`. It is the public test framework of the package. It contains `TestService`, `WorkerFactory`, `WorkerMock`, `ActivityMocker` and the time skipping tools.
- `testing/api` contains the generated test service classes.
- `Temporal\Workflow` and `Temporal\Activity` are static facades. They extend `Internal\Support\Facade`. They call the methods of the current context. The SDK sets this context with `Facade::setCurrentContext()`. Then it calls the workflow or activity code.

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
- In both codecs, `payloads`, `header` and `failure` contain the binary form of the Temporal API messages `Payloads`, `Header` and `Failure`. `JsonCodec` encodes them in base64.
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
- `make generate-client` makes `ServiceClient`, `OperatorClient` and `CloudClient` from the gRPC stubs in `roadrunner/api-dto`.
- `ServiceClient::create()` makes an insecure connection. `ServiceClient::createSSL()` makes a TLS connection. `withAuthKey()` adds the `Authorization: Bearer` metadata.
- `ContextInterface` holds the deadline, the metadata and the retry options of a call.
- `BaseClient` retries the retryable status codes with `RpcRetryOptions`. It converts `DEADLINE_EXCEEDED` to `TimeoutException` and `CANCELLED` to `CanceledException`.
- `withInterceptorPipeline()` sends each call through a `GrpcClientInterceptor` pipeline.
- A worker sends activity heartbeats through the RoadRunner RPC, not through gRPC.

## Data conversion

- Workflow and activity arguments and results go through `DataConverterInterface` as `ValuesInterface`.
- `DataConverter::createDefault()` tries the converters in this order: `NullConverter`, `BinaryConverter`, `ProtoJsonConverter`, `ProtoConverter`, `JsonConverter`.

## Extension points

- Interceptors are in `src/Interceptor`. Each call group has an interface: workflow client, workflow inbound, workflow outbound, activity inbound, activity outbound, activity client, gRPC client.
- A `PipelineProvider` (`SimplePipelineProvider`) builds a pipeline for each interceptor interface.
- Plugins are in `src/Plugin`. `PluginRegistry` holds them. A plugin implements one or more of `ConnectionPluginInterface`, `ClientPluginInterface`, `ScheduleClientPluginInterface` and `WorkerPluginInterface`. `TemporalPluginInterface` combines all four.
- `Worker\FeatureFlags` holds static flags that change the SDK behavior. Set the flags before you use other SDK classes.

## Rules

- Put a behavior change that can affect existing workflows behind a flag in `Worker\FeatureFlags`.
- When you change the command names, the command options or the message format, make the same change in `temporalio/roadrunner-temporal`.
