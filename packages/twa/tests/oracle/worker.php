<?php

declare(strict_types=1);

use Psr\Log\NullLogger;
use React\Promise\PromiseInterface;
use RoadRunner\Temporal\DTO\V1\Frame;
use RoadRunner\Temporal\DTO\V1\Message;
use Temporal\Api\Common\V1\ActivityType;
use Temporal\Api\Common\V1\Payloads;
use Temporal\Api\Common\V1\WorkflowExecution as WorkflowExecutionMessage;
use Temporal\Api\Common\V1\WorkflowType;
use Temporal\Api\Failure\V1\ActivityFailureInfo;
use Temporal\Api\Failure\V1\ApplicationFailureInfo;
use Temporal\Api\Failure\V1\CanceledFailureInfo;
use Temporal\Api\Failure\V1\ChildWorkflowExecutionFailureInfo;
use Temporal\Api\Failure\V1\Failure;
use Temporal\Api\Failure\V1\NexusHandlerFailureInfo;
use Temporal\Api\Failure\V1\NexusOperationFailureInfo;
use Temporal\Api\Failure\V1\ServerFailureInfo;
use Temporal\Api\Failure\V1\TerminatedFailureInfo;
use Temporal\Api\Failure\V1\TimeoutFailureInfo;
use Google\Protobuf\Internal\Message as ProtobufMessage;
use Temporal\DataConverter\Bytes;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\EncodedValues;
use Temporal\DataConverter\Type;
use Temporal\DataConverter\ValuesInterface;
use Temporal\Exception\ExceptionInterceptor;
use Temporal\Exception\ExceptionInterceptorInterface;
use Temporal\Interceptor\HeaderInterface;
use Temporal\Interceptor\SimplePipelineProvider;
use Temporal\Interceptor\Trait\WorkflowInboundCallsInterceptorTrait;
use Temporal\Interceptor\Trait\WorkflowOutboundCallsInterceptorTrait;
use Temporal\Interceptor\WorkflowInbound\QueryInput;
use Temporal\Interceptor\WorkflowInbound\UpdateInput;
use Temporal\Interceptor\WorkflowInbound\WorkflowInput;
use Temporal\Interceptor\WorkflowInboundCallsInterceptor;
use Temporal\Interceptor\WorkflowOutboundCalls\CompleteInput;
use Temporal\Interceptor\WorkflowOutboundCalls\ExecuteActivityInput;
use Temporal\Interceptor\WorkflowOutboundCalls\ExecuteLocalActivityInput;
use Temporal\Interceptor\WorkflowOutboundCalls\ExecuteNexusOperationInput;
use Temporal\Interceptor\WorkflowOutboundCallsInterceptor;
use Temporal\Interceptor\WorkflowOutboundRequestInterceptor;
use Temporal\Internal\Support\Reflection;
use Temporal\Internal\Transport\Request\ExecuteActivity;
use Temporal\Internal\Transport\Request\ExecuteLocalActivity;
use Temporal\Internal\Transport\Request\GetVersion;
use Temporal\Worker\Transport\Command\RequestInterface;
use Temporal\Internal\Declaration\Prototype\WorkflowPrototype;
use Temporal\Internal\Declaration\Reader\WorkflowReader;
use Temporal\Internal\Declaration\WorkflowInstance\SignalQueueItem;
use Temporal\Internal\Workflow\NexusOperationStub;
use Temporal\Internal\Workflow\Proxy;
use Spiral\Attributes\AttributeReader;
use Temporal\Worker\FeatureFlags;
use Temporal\Worker\Transport\Command\Client\Request;
use Temporal\Worker\Transport\CommandBatch;
use Temporal\Worker\Transport\HostConnectionInterface;
use Temporal\Worker\Transport\RPCConnectionInterface;
use Temporal\WorkerFactory;
use Temporal\Workflow;
use Temporal\Workflow\HandlerUnfinishedPolicy;
use Temporal\Workflow\WorkflowContextInterface;
use Temporal\Workflow\WorkflowExecution;

require $argv[1] . '/vendor/autoload.php';

$reports = \fopen('php://fd/0', 'w');
$signalHasHeader = \property_exists(SignalQueueItem::class, 'header');
if (!$signalHasHeader) {
    report(['refusal' => 'The PHP worker of the tool needs temporal/sdk 2.22 or later, but the project has no temporal/sdk or an older one. Install the version of temporal/sdk that this package belongs to.']);
    exit(1);
}

require __DIR__ . '/FrameReader.php';

\error_reporting(\E_ALL & ~\E_DEPRECATED);

final class Refusal extends \RuntimeException {}

final class Observer implements WorkflowInboundCallsInterceptor, WorkflowOutboundCallsInterceptor, WorkflowOutboundRequestInterceptor, ExceptionInterceptorInterface
{
    use WorkflowInboundCallsInterceptorTrait;
    use WorkflowOutboundCallsInterceptorTrait;

    private ?WorkflowContextInterface $context = null;
    private array $results = [];
    private array $versions = [];
    private array $returnTypes = [];
    public ?string $error = null;
    private bool $completes = false;
    public bool $old = false;
    public array $nexus = [];

    public function __construct(
        private readonly string $project,
    ) {}

    public function execute(WorkflowInput $input, callable $next): void
    {
        $this->context = Workflow::getCurrentContext();
        $signals = $this->context->getWorkflowInstance()->getSignalDispatcher();
        $dispatch = (new \ReflectionProperty($signals, 'onSignal'))->getValue($signals);
        $signals->onSignal(fn(string $name, callable $handler, ValuesInterface $values, HeaderInterface $header): mixed => $dispatch(
            $name,
            fn(ValuesInterface $values): mixed => $this->watch(static fn(): mixed => $handler($values)),
            $values,
            $header,
        ));
        $next($input);
    }

    public function complete(CompleteInput $input, callable $next): PromiseInterface
    {
        $this->completes = true;

        return $next($input);
    }

    public function handleUpdate(UpdateInput $input, callable $next): mixed
    {
        return $this->watch(static fn(): mixed => $next($input));
    }

    public function validateUpdate(UpdateInput $input, callable $next): void
    {
        $this->watch(static fn(): mixed => $next($input));
    }

    public function handleQuery(QueryInput $input, callable $next): mixed
    {
        return $this->watch(static fn(): mixed => $next($input));
    }

    public function isRetryable(\Throwable $e): bool
    {
        $this->record($e);

        return ExceptionInterceptor::createDefault()->isRetryable($e);
    }

    public function executeActivity(ExecuteActivityInput $input, callable $next): PromiseInterface
    {
        return $this->remember($next($input), $input->type, $input->returnType);
    }

    public function executeLocalActivity(ExecuteLocalActivityInput $input, callable $next): PromiseInterface
    {
        return $this->remember($next($input), $input->type, $input->returnType);
    }

    public function executeNexusOperation(ExecuteNexusOperationInput $input, callable $next): PromiseInterface
    {
        return $this->remember($next($input), $input->operation, $input->returnType, 1);
    }

    public function handleOutboundRequest(RequestInterface $request, callable $next): PromiseInterface
    {
        if ($request instanceof ExecuteActivity || $request instanceof ExecuteLocalActivity) {
            $this->results[$request->getID()] = [null];
        }
        if ($request->getName() === 'ExecuteNexusOperation') {
            ['endpoint' => $endpoint, 'service' => $service, 'operation' => $operation] = $request->getOptions();
            $this->nexus[$request->getID()] = ['endpoint' => $endpoint, 'service' => $service, 'operation' => $operation];
        }
        if (!$request instanceof GetVersion) {
            return $next($request);
        }

        return \React\Promise\resolve(EncodedValues::fromValues([$this->versions[$request->getChangeId()] ??= $this->old ? $request->getMinSupported() : $request->getMaxSupported()]));
    }

    private function remember(PromiseInterface $call, string $name, mixed $type, int $later = 0): PromiseInterface
    {
        $id = (new \ReflectionProperty(Request::class, 'lastID'))->getValue() - $later;
        $this->results[$id] = defaultResults($name, $type);
        $this->returnTypes[$id] = typeName($type);

        return $call;
    }

    private function watch(callable $call): mixed
    {
        try {
            return $call();
        } catch (\Throwable $error) {
            $this->record($error);
            throw $error;
        }
    }

    private function record(\Throwable $thrown): void
    {
        $error = $thrown;
        while ($error !== null && !$error instanceof \Error && !isMisuse($error)) {
            $error = $error->getPrevious();
        }
        if ($error === null || $this->error !== null) {
            return;
        }
        [$file, $line] = isMisuse($error) ? $this->callPlace($error) : [\realpath($error->getFile()), $error->getLine()];
        $file = \substr($file, \strlen($this->project) + 1);
        $class = (new \ReflectionClass($error))->getShortName();
        $this->error = "{$class}: {$error->getMessage()} at {$file}:{$line}";
    }

    private function callPlace(\Throwable $error): array
    {
        foreach ($error->getTrace() as $frame) {
            $file = \realpath($frame['file'] ?? '') ?: '';
            if (\str_starts_with($file, $this->project . '/') && !\str_starts_with($file, $this->project . '/vendor/')) {
                return [$file, $frame['line']];
            }
        }

        return [\realpath($error->getFile()), $error->getLine()];
    }

    public function returnType(int $id): ?string
    {
        return $this->returnTypes[$id] ?? null;
    }

    public function report(array $commands): array
    {
        return [
            'commands' => $commands,
            'workflow' => $this->context === null ? null : properties($this->context->getInstance()),
            'handlers' => $this->context === null || !interruptsHandlers($this->context),
            'error' => $this->error,
            'completes' => $this->completes,
            'results' => (object) $this->results,
            'types' => (object) $this->returnTypes,
        ];
    }
}

final class ModelHost implements HostConnectionInterface, RPCConnectionInterface
{
    private const TASK_QUEUE = 'model';
    private const RUN_ID = 'run';
    private const HOST_LEFT = 1;

    private readonly DataConverter $converter;
    private readonly FrameReader $reader;
    private readonly Observer $observer;
    private readonly WorkflowPrototype $prototype;
    private int $historyLength = 0;
    private int $task = 0;
    private bool $querying = false;

    public function __construct()
    {
        $this->converter = DataConverter::createDefault();
        $this->reader = new FrameReader($this->converter);
        $this->observer = new Observer(\realpath($GLOBALS['argv'][1]));
    }

    public function serve(string $workflow): void
    {
        $this->prototype = (new WorkflowReader(new AttributeReader()))->fromClass($workflow);
        Request::resetLastId(0);
        $factory = new WorkerFactory($this->converter, $this);
        $factory
            ->newWorker(self::TASK_QUEUE, exceptionInterceptor: $this->observer, interceptorProvider: new SimplePipelineProvider([$this->observer]), logger: new NullLogger())
            ->registerWorkflowTypes($workflow);
        $factory->run($this);
    }

    public function waitBatch(): ?CommandBatch
    {
        $batch = \json_decode(\fgets(\STDIN), true, flags: \JSON_THROW_ON_ERROR);
        if ($batch === null) {
            exit(self::HOST_LEFT);
        }
        if ($batch === []) {
            return null;
        }
        if (isset($batch['query'])) {
            return $this->query($batch['query']);
        }

        if ($batch['newTask']) {
            ++$this->task;
        }
        $messages = $batch['messages'];
        $this->historyLength += \count($messages);
        try {
            $frame = new Frame(['messages' => \array_map($this->message(...), $messages)]);
        } catch (Refusal $refusal) {
            report(['refusal' => $refusal->getMessage()]);
            exit(self::HOST_LEFT);
        }

        return $this->batch($frame, $batch['replay']);
    }

    public function send(string $frame): void
    {
        if ($this->querying) {
            report(['query' => $this->reader->answer($frame), 'error' => $this->observer->error]);
            exit;
        }
        $commands = $this->reader->commands($frame);
        report($this->observer->report($commands));
    }

    public function error(\Throwable $error): void
    {
        throw $error;
    }

    public function call(string $method, $payload): never
    {
        throw new \LogicException("Unexpected RPC call {$method}");
    }

    private function message(array $message): Message
    {
        return match ($message['message']) {
            'start' => $this->start($message),
            'cancel' => $this->request('CancelWorkflow', [], []),
            'signal' => $this->request(
                'InvokeSignal',
                ['name' => $message['name']],
                typed($message['args'], ($this->prototype->getSignalHandlers()[$message['name']] ?? null)?->method),
            ),
            'update' => $this->request(
                'InvokeUpdate',
                ['name' => $message['name'], 'updateId' => $message['update']],
                typed($message['args'], ($this->prototype->getUpdateHandlers()[$message['name']] ?? null)?->method),
            ),
            'value' => new Message([
                'id' => $message['id'],
                'payloads' => $this->encode([value($message['value'], $this->observer->returnType($message['id']))]),
            ]),
            'started' => $this->started($message),
            'empty' => new Message(['id' => $message['id']]),
            'child' => new Message(['id' => $message['id'], 'payloads' => $this->encode([new WorkflowExecution($message['child'], 'child-run')])]),
            'error' => new Message(['id' => $message['id'], 'failure' => $this->failure($message['error'], $message['id'])]),
        };
    }

    private function started(array $message): Message
    {
        $this->observer->nexus[$message['id'] - 1]['operation_token'] = $message['value']['token'];

        return new Message(['id' => $message['id'], 'payloads' => $this->encode([$message['value']])]);
    }

    private function start(array $message): Message
    {
        $this->observer->old = $message['old'];

        return $this->request('StartWorkflow', [
            'info' => [
                'WorkflowExecution' => ['ID' => 'workflow', 'RunID' => self::RUN_ID],
                'WorkflowType' => ['Name' => $message['name']],
                'TaskQueueName' => self::TASK_QUEUE,
                'Namespace' => 'default',
                'Attempt' => 1,
            ],
        ], typed($message['args'], $this->prototype->getHandler()));
    }

    private function query(array $query): ?CommandBatch
    {
        $process = \pcntl_fork();
        if ($process !== 0) {
            \pcntl_waitpid($process, $status);
            return $this->waitBatch();
        }
        $this->querying = true;
        $method = ($this->prototype->getQueryHandlers()[$query['name']] ?? null)?->method;
        $message = $this->request('InvokeQuery', ['name' => $query['name']], typed($query['args'], $method));

        return $this->batch(new Frame(['messages' => [$message]]), false);
    }

    private function batch(Frame $frame, bool $replay): CommandBatch
    {
        return new CommandBatch($frame->serializeToString(), [
            'taskQueue' => self::TASK_QUEUE,
            'tickTime' => \gmdate('Y-m-d\TH:i:s.000\Z', $this->task),
            'replay' => $replay,
            'history_length' => $this->historyLength,
        ]);
    }

    private function request(string $command, array $options, array $arguments): Message
    {
        return new Message([
            'command' => $command,
            'options' => \json_encode((object) $options, \JSON_THROW_ON_ERROR),
            'run_id' => self::RUN_ID,
            'payloads' => $this->encode($arguments),
        ]);
    }

    private function encode(array $values): Payloads
    {
        return EncodedValues::fromValues($values, $this->converter)->toPayloads();
    }

    private function failure(array $error, int $id): Failure
    {
        $failure = new Failure(['message' => \is_string($error['message']) ? $error['message'] : '']);
        $details = isset($error['details']) ? $this->encode($error['details']) : null;
        match ($error['class']) {
            'ActivityFailure' => $failure->setActivityFailureInfo(new ActivityFailureInfo([
                'activity_type' => new ActivityType(['name' => \is_string($error['activityType'] ?? null) ? $error['activityType'] : 'activity']),
                'activity_id' => \is_string($error['activityId'] ?? null) ? $error['activityId'] : '',
            ])),
            'ChildWorkflowFailure' => $failure->setChildWorkflowExecutionFailureInfo(new ChildWorkflowExecutionFailureInfo([
                'workflow_type' => new WorkflowType(['name' => \is_string($error['workflowType'] ?? null) ? $error['workflowType'] : 'child']),
                'workflow_execution' => new WorkflowExecutionMessage(['workflow_id' => 'child']),
            ])),
            'NexusOperationFailure' => $failure->setNexusOperationExecutionFailureInfo(
                new NexusOperationFailureInfo($this->observer->nexus[$id] ?? $this->observer->nexus[$id - 1]),
            ),
            'CanceledFailure' => $failure->setCanceledFailureInfo(new CanceledFailureInfo(['details' => $details])),
            'ApplicationFailure' => $failure->setApplicationFailureInfo(new ApplicationFailureInfo([
                'type' => \is_string($error['type'] ?? null) ? $error['type'] : '',
                'non_retryable' => $error['nonRetryable'] ?? false,
                'details' => $details,
            ])),
            'TimeoutFailure' => $failure->setTimeoutFailureInfo(new TimeoutFailureInfo(['timeout_type' => $error['timeoutType'] ?? 1, 'last_heartbeat_details' => $details])),
            'TerminatedFailure' => $failure->setTerminatedFailureInfo(new TerminatedFailureInfo()),
            'ServerFailure' => $failure->setServerFailureInfo(new ServerFailureInfo(['non_retryable' => $error['nonRetryable'] ?? true])),
            'HandlerException' => $failure->setNexusHandlerFailureInfo(new NexusHandlerFailureInfo(['type' => $error['type'] ?? 'INTERNAL'])),
        };

        return $error['previous'] === null ? $failure : $failure->setCause($this->failure($error['previous'], $id));
    }
}

function storedProperties(object|string $class): iterable
{
    foreach ((new \ReflectionClass($class))->getProperties() as $property) {
        if (!$property->isStatic() && (\PHP_VERSION_ID < 80400 || !$property->isVirtual())) {
            yield $property;
        }
    }
}

function properties(object $object, array $path = []): array
{
    $path[\spl_object_id($object)] = true;
    $fields = [];
    foreach (storedProperties($object) as $property) {
        $value = null;
        if ($property->isInitialized($object)) {
            $value = \PHP_VERSION_ID >= 80400 ? $property->getRawValue($object) : $property->getValue($object);
        }
        $fields[$property->getName()] = dump($value, $path);
    }

    return $fields;
}

function dump(mixed $value, array $path = []): mixed
{
    return match (true) {
        \is_array($value) => \array_map(static fn(mixed $item): mixed => dump($item, $path), $value),
        !\is_object($value) => $value,
        $value instanceof \BackedEnum => $value->value,
        $value instanceof \UnitEnum => $value->name,
        isset($path[\spl_object_id($value)]) => ['$ref' => $value::class],
        $value instanceof \Closure, $value instanceof \Generator, \str_starts_with($value::class, 'Temporal\\Internal\\') => $value::class,
        default => properties($value, $path),
    };
}

function isMisuse(\Throwable $error): bool
{
    $origin = $error->getTrace()[0]['class'] ?? '';

    return \is_a($origin, Proxy::class, true) || \in_array($origin, [Reflection::class, NexusOperationStub::class], true);
}

function typeName(mixed $type): ?string
{
    return match (true) {
        $type instanceof \ReflectionNamedType, $type instanceof Type => $type->getName(),
        \is_string($type) => $type,
        default => null,
    };
}

function defaultResults(string $name, mixed $type): ?array
{
    $type = typeName($type);

    return match (true) {
        $type === null, \in_array($type, ['void', 'null'], true) => [null],
        $type === 'bool' => [true, false],
        $type === 'true' => [true],
        $type === 'false' => [false],
        $type === 'int' => [1],
        $type === 'float' => [1.0],
        $type === 'string' => [$name],
        $type === 'array' => [[]],
        default => null,
    };
}

function interruptsHandlers(WorkflowContextInterface $context): bool
{
    $prototype = $context->getWorkflowInstance()->getPrototype();
    $running = $context->getHandlerState();
    $isReported = static fn(?object $definition): bool => $definition?->policy !== HandlerUnfinishedPolicy::Abandon;
    foreach ($running->getRunningSignals() as $name => $_) {
        if ($isReported($prototype->getSignalHandlers()[$name] ?? null)) {
            return true;
        }
    }
    foreach ($running->getRunningUpdates() as $update) {
        if ($isReported($prototype->getUpdateHandlers()[$update['name']] ?? null)) {
            return true;
        }
    }

    return false;
}

function typed(array $arguments, ?\ReflectionFunctionAbstract $handler): array
{
    $parameters = $handler?->getParameters() ?? [];
    foreach ($arguments as $index => $argument) {
        $type = $parameters[$index] ?? null;
        $arguments[$index] = value($argument, typeName($type?->getType()));
    }

    return $arguments;
}

function value(mixed $value, ?string $type): mixed
{
    if ($type !== null && \is_a($type, Bytes::class, true)) {
        if (!\is_string($value)) {
            throw new Refusal("The value of the type {$type} must be a string");
        }

        return new Bytes($value);
    }
    if ($type !== null && \is_a($type, ProtobufMessage::class, true)) {
        $message = new $type();
        try {
            $message->mergeFromJsonString(\json_encode($value, \JSON_THROW_ON_ERROR));
        } catch (\Throwable $error) {
            throw new Refusal("The value of the type {$type} must be the JSON form of the message: {$error->getMessage()}");
        }

        return $message;
    }

    return $value;
}

function report(array $value): void
{
    global $reports;
    \fwrite($reports, \json_encode($value, \JSON_THROW_ON_ERROR) . "\n");
}

function describe(string $workflow): array
{
    $prototype = (new WorkflowReader(new AttributeReader()))->fromClass($workflow);
    $defaults = [];
    foreach (storedProperties($workflow) as $property) {
        $defaults[$property->getName()] = dump($property->getDefaultValue());
    }

    return [
        'name' => $prototype->getID(),
        'signals' => \array_keys($prototype->getSignalHandlers()),
        'updates' => \array_keys($prototype->getUpdateHandlers()),
        'queries' => \array_keys($prototype->getQueryHandlers()),
        'properties' => (object) $defaults,
    ];
}

function declaredTypes(): array
{
    $types = [...\get_declared_interfaces(), ...\get_declared_traits(), ...\get_declared_classes()];

    return \array_filter($types, static fn(string $type): bool => !\str_contains($type, '@anonymous'));
}

function load(string $types): void
{
    if (!\is_file($types)) {
        return;
    }
    foreach (\file($types, \FILE_IGNORE_NEW_LINES | \FILE_SKIP_EMPTY_LINES) as $type) {
        \class_exists($type);
    }
}

$settings = \json_decode($argv[3], true, flags: \JSON_THROW_ON_ERROR);
foreach ($settings['flags'] as $name => $enabled) {
    FeatureFlags::${$name} = $enabled;
}

$_SERVER['RR_CODEC'] = 'protobuf';

if (!\class_exists($argv[2]) && !\interface_exists($argv[2]) && !\trait_exists($argv[2])) {
    report(['refusal' => \sprintf('The autoloader of the project does not find the class %s. Check the autoload paths in composer.json.', $argv[2])]);
    exit(1);
}
report(describe($argv[2]));
$childTypes = __DIR__ . '/types.txt';
do {
    load($childTypes);
    $process = \pcntl_fork();
    if ($process === 0) {
        report([\getmypid()]);
        $parentTypes = declaredTypes();
        (new ModelHost())->serve($argv[2]);
        \file_put_contents($childTypes, \implode("\n", \array_diff(declaredTypes(), $parentTypes)));
        exit;
    }
    \pcntl_waitpid($process, $status);
} while ($status === 0);
