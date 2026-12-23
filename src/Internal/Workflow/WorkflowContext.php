<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Internal\Workflow;

use Internal\Destroy\Destroyable;
use Psr\Log\LoggerInterface;
use Ramsey\Uuid\UuidInterface;
use React\Promise\Deferred;
use React\Promise\Exception\LengthException;
use React\Promise\PromiseInterface;
use Temporal\Exception\Failure\TemporalFailure;
use Temporal\Exception\IllegalStateException;
use Temporal\Activity\ActivityOptions;
use Temporal\Activity\ActivityOptionsInterface;
use Temporal\Activity\LocalActivityOptions;
use Temporal\Api\Sdk\V1\EnhancedStackTrace;
use Temporal\Common\SearchAttributes\SearchAttributeKey;
use Temporal\Common\SearchAttributes\SearchAttributeUpdate;
use Temporal\Common\SideEffectOptions;
use Temporal\Common\Uuid;
use Temporal\DataConverter\ActivitySerializationContext;
use Temporal\DataConverter\DataConverterInterface;
use Temporal\DataConverter\EncodedValues;
use Temporal\DataConverter\SerializationContext;
use Temporal\DataConverter\Type;
use Temporal\DataConverter\ValuesInterface;
use Temporal\DataConverter\WorkflowSerializationContext;
use Temporal\Interceptor\HeaderInterface;
use Temporal\Interceptor\WorkflowOutboundCalls\AwaitInput;
use Temporal\Interceptor\WorkflowOutboundCalls\AwaitWithTimeoutInput;
use Temporal\Interceptor\WorkflowOutboundCalls\CompleteInput;
use Temporal\Interceptor\WorkflowOutboundCalls\ContinueAsNewInput;
use Temporal\Interceptor\WorkflowOutboundCalls\ExecuteActivityInput;
use Temporal\Interceptor\WorkflowOutboundCalls\ExecuteChildWorkflowInput;
use Temporal\Interceptor\WorkflowOutboundCalls\ExecuteLocalActivityInput;
use Temporal\Interceptor\WorkflowOutboundCalls\GetVersionInput;
use Temporal\Interceptor\WorkflowOutboundCalls\PanicInput;
use Temporal\Interceptor\WorkflowOutboundCalls\SideEffectInput;
use Temporal\Interceptor\WorkflowOutboundCalls\TimerInput;
use Temporal\Interceptor\WorkflowOutboundCalls\UpsertMemoInput;
use Temporal\Interceptor\WorkflowOutboundCalls\UpsertSearchAttributesInput;
use Temporal\Interceptor\WorkflowOutboundCalls\UpsertTypedSearchAttributesInput;
use Temporal\Interceptor\WorkflowOutboundCallsInterceptor;
use Temporal\Interceptor\WorkflowOutboundRequestInterceptor;
use Temporal\Internal\Declaration\EntityNameValidator;
use Temporal\Internal\Declaration\WorkflowInstance\QueryDispatcher;
use Temporal\Internal\Declaration\WorkflowInstance\SignalDispatcher;
use Temporal\Internal\Declaration\WorkflowInstance\UpdateDispatcher;
use Temporal\Internal\Declaration\WorkflowInstanceInterface;
use Temporal\Internal\Interceptor\HeaderCarrier;
use Temporal\Internal\Interceptor\Pipeline;
use Temporal\Internal\ServiceContainer;
use Temporal\Internal\Promise\WorkflowPromise;
use Temporal\Internal\Support\DateInterval;
use Temporal\Internal\Support\StackRenderer;
use Temporal\Internal\Transport\ClientInterface;
use Temporal\Internal\Transport\CompletableResultInterface;
use Temporal\Internal\Transport\Request\Cancel;
use Temporal\Internal\Transport\Request\CompleteWorkflow;
use Temporal\Internal\Transport\Request\ContinueAsNew;
use Temporal\Internal\Transport\Request\ExecuteActivity;
use Temporal\Internal\Transport\Request\ExecuteChildWorkflow;
use Temporal\Internal\Transport\Request\ExecuteLocalActivity;
use Temporal\Internal\Transport\Request\GetVersion;
use Temporal\Internal\Transport\Request\NewTimer;
use Temporal\Internal\Transport\Request\Panic;
use Temporal\Internal\Transport\Request\SideEffect;
use Temporal\Internal\Transport\Request\SignalExternalWorkflow;
use Temporal\Internal\Transport\Request\UpsertMemo;
use Temporal\Internal\Transport\Request\UpsertSearchAttributes;
use Temporal\Internal\Transport\Request\UpsertTypedSearchAttributes;
use Temporal\Internal\Workflow\Process\Awaiter;
use Temporal\Internal\Workflow\Process\HandlerState;
use Temporal\Promise;
use Temporal\Worker\FeatureFlags;
use Temporal\Worker\Transport\Command\RequestInterface;
use Temporal\Workflow;
use Temporal\Workflow\ActivityStubInterface;
use Temporal\Workflow\AwaitOptions;
use Temporal\Workflow\ChildWorkflowOptions;
use Temporal\Workflow\ChildWorkflowStubInterface;
use Temporal\Workflow\ContinueAsNewOptions;
use Temporal\Workflow\ExternalWorkflowStubInterface;
use Temporal\Workflow\Mutex;
use Temporal\Workflow\NexusOperationOptions;
use Temporal\Workflow\TimerOptions;
use Temporal\Workflow\WorkflowContextInterface;
use Temporal\Workflow\WorkflowExecution;
use Temporal\Workflow\WorkflowInfo;

use function React\Promise\reject;
use function React\Promise\resolve;

/**
 * Root, the most top level WorkflowContext that unites all relevant contexts, handlers, options,
 * states, etc.
 *
 * @internal
 */
class WorkflowContext implements WorkflowContextInterface, HeaderCarrier, Destroyable
{
    /**
     * Contains conditional groups that contains tuple of a condition callable and its promise
     * @var array<non-empty-string, array<int<0, max>, array{callable, Deferred}>>
     */
    protected array $awaits = [];

    protected array $trace = [];
    protected bool $continueAsNew = false;
    protected bool $readonly = true;
    protected bool $inReadOnlyCallback = false;
    protected bool $evicted = false;
    protected ?string $currentDetails = null;
    protected int $childWorkflowSequence = 0;
    private ?WorkflowSerializationContext $serializationContext = null;

    /** @var Pipeline<WorkflowOutboundRequestInterceptor, PromiseInterface> */
    private Pipeline $requestInterceptor;

    /** @var Pipeline<WorkflowOutboundCallsInterceptor, PromiseInterface> */
    private Pipeline $callsInterceptor;

    private readonly QueryDispatcher $queryDispatcher;
    private readonly SignalDispatcher $signalDispatcher;
    private readonly UpdateDispatcher $updateDispatcher;

    /**
     * @param HandlerState $handlers Counter of active Update and Signal handlers
     */
    public function __construct(
        protected ServiceContainer $services,
        protected ClientInterface $client,
        protected WorkflowInstanceInterface&Destroyable $workflowInstance,
        public Input $input,
        protected ?ValuesInterface $lastCompletionResult = null,
        protected HandlerState $handlers = new HandlerState(),
    ) {
        $this->queryDispatcher = $this->workflowInstance->getQueryDispatcher();
        $this->signalDispatcher = $this->workflowInstance->getSignalDispatcher();
        $this->updateDispatcher = $this->workflowInstance->getUpdateDispatcher();

        $this->requestInterceptor = $services->interceptorProvider
            ->getPipeline(WorkflowOutboundRequestInterceptor::class);
        $this->callsInterceptor = $services->interceptorProvider
            ->getPipeline(WorkflowOutboundCallsInterceptor::class);
    }

    public function getWorkflowInstance(): WorkflowInstanceInterface
    {
        return $this->workflowInstance;
    }

    public function getInstance(): object
    {
        return $this->workflowInstance->getContext();
    }

    public function now(): \DateTimeInterface
    {
        return $this->services->env->now();
    }

    public function getRunId(): string
    {
        return $this->input->info->execution->getRunID();
    }

    public function getInfo(): WorkflowInfo
    {
        return $this->input->info;
    }

    public function getHeader(): HeaderInterface
    {
        return $this->input->header;
    }

    public function getInput(): ValuesInterface
    {
        return $this->input->input;
    }

    public function setReadonly(bool $value = true): static
    {
        $this->readonly = $value;
        return $this;
    }

    public function isReadonly(): bool
    {
        return $this->readonly || $this->inReadOnlyCallback;
    }

    public function assertWritable(): void
    {
        $this->assertOutsideReadOnlyCallback();

        if ($this->readonly) {
            throw new \RuntimeException('Workflow is not initialized.');
        }
    }

    public function assertOutsideReadOnlyCallback(): void
    {
        if ($this->inReadOnlyCallback) {
            throw new IllegalStateException(
                'Workflow calls that send commands are not allowed inside read-only callbacks.',
            );
        }
    }

    /**
     * @template T
     * @param callable(): T $callback
     * @return T
     */
    public function runReadOnly(callable $callback): mixed
    {
        Awaiter::enterReadOnly();

        try {
            if ($this->inReadOnlyCallback || !FeatureFlags::$readOnlyWorkflowCallbacks) {
                return $callback();
            }

            $this->inReadOnlyCallback = true;

            try {
                return $callback();
            } finally {
                $this->inReadOnlyCallback = false;
            }
        } finally {
            Awaiter::leave();
        }
    }

    public function withInput(Input $input): static
    {
        $clone = clone $this;
        $clone->awaits = &$this->awaits;
        /** @psalm-suppress UnsupportedPropertyReferenceUsage */
        $clone->inReadOnlyCallback = &$this->inReadOnlyCallback;
        /** @psalm-suppress UnsupportedPropertyReferenceUsage */
        $clone->evicted = &$this->evicted;
        $clone->trace = &$this->trace;
        $clone->input = $input;
        $clone->serializationContext = null;
        $clone->childWorkflowSequence = &$this->childWorkflowSequence;
        return $clone;
    }

    public function getLastCompletionResultValues(): ?ValuesInterface
    {
        return $this->lastCompletionResult;
    }

    public function getLastCompletionResult(mixed $type = null): mixed
    {
        return $this->lastCompletionResult?->getValue(0, $type);
    }

    public function getClient(): ClientInterface
    {
        return $this->client;
    }

    public function registerQuery(string $queryType, callable $handler, string $description): WorkflowContextInterface
    {
        EntityNameValidator::validateQueryMethod($queryType);
        $this->queryDispatcher->addQueryHandler($queryType, $handler, $description);

        return $this;
    }

    public function registerSignal(string $queryType, callable $handler, string $description): WorkflowContextInterface
    {
        EntityNameValidator::validateSignalMethod($queryType);
        $this->signalDispatcher->addSignalHandler($queryType, $handler, $description);

        return $this;
    }

    public function registerDynamicSignal(callable $handler): WorkflowContextInterface
    {
        $this->signalDispatcher->setDynamicSignalHandler($handler);

        return $this;
    }

    public function registerDynamicQuery(callable $handler): WorkflowContextInterface
    {
        $this->queryDispatcher->setDynamicQueryHandler($handler);

        return $this;
    }

    public function registerDynamicUpdate(callable $handler, ?callable $validator = null): WorkflowContextInterface
    {
        $this->updateDispatcher->setDynamicUpdateHandler($handler, $validator);

        return $this;
    }

    public function registerUpdate(string $name, callable $handler, ?callable $validator, string $description): static
    {
        EntityNameValidator::validateUpdateMethod($name);
        $this->updateDispatcher->addUpdateHandler($name, $handler, $validator, $description);

        return $this;
    }

    public function getVersion(string $changeId, int $minSupported, int $maxSupported): PromiseInterface
    {
        return WorkflowPromise::of($this->callsInterceptor->with(
            fn(GetVersionInput $input): PromiseInterface => EncodedValues::decodePromise(
                $this->request(new GetVersion($input->changeId, $input->minSupported, $input->maxSupported)),
                Type::TYPE_ANY,
            ),
            /** @see WorkflowOutboundCallsInterceptor::getVersion() */
            'getVersion',
        )(new GetVersionInput($changeId, $minSupported, $maxSupported)));
    }

    public function sideEffect(callable $context, ?SideEffectOptions $options = null): PromiseInterface
    {
        $value = null;
        $closure = $context(...);

        try {
            if (!$this->isReplaying()) {
                $value = $this->runReadOnly(
                    fn(): mixed => $this->callsInterceptor->with(
                        $closure,
                        /** @see WorkflowOutboundCallsInterceptor::sideEffect() */
                        'sideEffect',
                    )(new SideEffectInput($closure, $options)),
                );
            }
        } catch (\Throwable $e) {
            return WorkflowPromise::of($this->panic($e));
        }

        $returnType = null;
        try {
            $reflection = new \ReflectionFunction($closure);
            $returnType = $reflection->getReturnType();
        } catch (\Throwable) {
        }

        $last = fn(): PromiseInterface => EncodedValues::decodePromise(
            $this->request(
                new SideEffect(
                    EncodedValues::fromValues([$value]),
                    $options === null ? [] : $this->services->marshaller->marshal($options),
                ),
            ),
            $returnType,
        );
        return WorkflowPromise::of($last());
    }

    public function isReplaying(): bool
    {
        return $this->evicted || $this->services->env->isReplaying();
    }

    public function evict(): void
    {
        $this->evicted = true;
    }

    public function isEvicted(): bool
    {
        return $this->evicted;
    }

    public function complete(?array $result = null, ?\Throwable $failure = null): PromiseInterface
    {
        if ($failure !== null) {
            $this->signalDispatcher->clearSignalQueue();
        }

        return WorkflowPromise::of($this->callsInterceptor->with(
            function (CompleteInput $input): PromiseInterface {
                $values = $input->result !== null
                    ? EncodedValues::fromValues($input->result)
                    : EncodedValues::empty();

                return $this->request(
                    new CompleteWorkflow($values, $input->failure),
                    false,
                );
            },
            /** @see WorkflowOutboundCallsInterceptor::complete() */
            'complete',
        )(new CompleteInput($result, $failure)));
    }

    public function panic(?\Throwable $failure = null): PromiseInterface
    {
        return WorkflowPromise::of($this->callsInterceptor->with(
            function (PanicInput $failure): PromiseInterface {
                if ($failure->failure !== null) {
                    TemporalFailure::bindSerializationContext($failure->failure, $this->getSerializationContext());
                }

                return $this->request(new Panic($failure->failure), false);
            },
            /** @see WorkflowOutboundCallsInterceptor::panic() */
            'panic',
        )(new PanicInput($failure)));
    }

    public function continueAsNew(
        string $type,
        array $args = [],
        ?ContinueAsNewOptions $options = null,
    ): PromiseInterface {
        return WorkflowPromise::of($this->callsInterceptor->with(
            function (ContinueAsNewInput $input): PromiseInterface {
                $this->continueAsNew = true;

                $request = new ContinueAsNew(
                    $input->type,
                    EncodedValues::fromValues($input->args),
                    $this->services->marshaller->marshal($input->options ?? new ContinueAsNewOptions()),
                    $this->getHeader(),
                );

                // must not be captured
                return $this->request($request, false);
            },
            /** @see WorkflowOutboundCallsInterceptor::continueAsNew() */
            'continueAsNew',
        )(new ContinueAsNewInput($type, $args, $options)));
    }

    public function newContinueAsNewStub(string $class, ?ContinueAsNewOptions $options = null): object
    {
        $options ??= new ContinueAsNewOptions();

        $workflow = $this->services->workflowsReader->fromClass($class);

        return new ContinueAsNewProxy($class, $workflow, $options, $this);
    }

    public function isContinuedAsNew(): bool
    {
        return $this->continueAsNew;
    }

    public function executeChildWorkflow(
        string $type,
        array $args = [],
        ?ChildWorkflowOptions $options = null,
        mixed $returnType = null,
    ): PromiseInterface {
        return WorkflowPromise::of($this->callsInterceptor->with(
            fn(ExecuteChildWorkflowInput $input): PromiseInterface => WorkflowPromise::unwrap($this
                ->newUntypedChildWorkflowStub($input->type, $input->options)
                ->executeAsync($input->args, $input->returnType)),
            /** @see WorkflowOutboundCallsInterceptor::executeChildWorkflow() */
            'executeChildWorkflow',
        )(new ExecuteChildWorkflowInput($type, $args, $options, $returnType)));
    }

    public function newUntypedChildWorkflowStub(
        string $type,
        ?ChildWorkflowOptions $options = null,
    ): ChildWorkflowStubInterface {
        $options ??= new ChildWorkflowOptions();

        return new ChildWorkflowStub(
            $this->services->marshaller,
            $type,
            $options,
            $this->getHeader(),
            $this->callsInterceptor,
        );
    }

    public function newChildWorkflowStub(
        string $class,
        ?ChildWorkflowOptions $options = null,
    ): object {
        $workflow = $this->services->workflowsReader->fromClass($class);
        $options = $options ?? (new ChildWorkflowOptions())
            ->withNamespace($this->getInfo()->namespace);

        return new ChildWorkflowProxy(
            $class,
            $workflow,
            $options,
            $this,
        );
    }

    public function newExternalWorkflowStub(string $class, WorkflowExecution $execution): object
    {
        $workflow = $this->services->workflowsReader->fromClass($class);

        $stub = $this->newUntypedExternalWorkflowStub($execution);

        return new ExternalWorkflowProxy($class, $workflow, $stub);
    }

    public function newUntypedExternalWorkflowStub(WorkflowExecution $execution): ExternalWorkflowStubInterface
    {
        return new ExternalWorkflowStub($execution, $this->callsInterceptor);
    }

    public function executeActivity(
        string $type,
        array $args = [],
        ?ActivityOptionsInterface $options = null,
        Type|string|\ReflectionClass|\ReflectionType|null $returnType = null,
    ): PromiseInterface {
        $isLocal = $options instanceof LocalActivityOptions;

        return WorkflowPromise::of($isLocal
            ? $this->callsInterceptor->with(
                fn(ExecuteLocalActivityInput $input): PromiseInterface => WorkflowPromise::unwrap($this
                    ->newUntypedActivityStub($input->options)
                    ->executeAsync($input->type, $input->args, $input->returnType, true)),
                /** @see WorkflowOutboundCallsInterceptor::executeLocalActivity() */
                'executeLocalActivity',
            )(new ExecuteLocalActivityInput($type, $args, $options, $returnType))
            : $this->callsInterceptor->with(
                fn(ExecuteActivityInput $input): PromiseInterface => WorkflowPromise::unwrap($this
                    ->newUntypedActivityStub($input->options)
                    ->executeAsync($input->type, $input->args, $input->returnType)),
                /** @see WorkflowOutboundCallsInterceptor::executeActivity() */
                'executeActivity',
            )(new ExecuteActivityInput($type, $args, $options, $returnType)));
    }

    public function newUntypedActivityStub(
        ?ActivityOptionsInterface $options = null,
    ): ActivityStubInterface {
        $options ??= new ActivityOptions();

        return new ActivityStub($this->services->marshaller, $options, $this->getHeader());
    }

    /**
     * @template T of object
     * @param class-string<T> $class
     * @return ActivityProxy<T>
     */
    public function newActivityStub(
        string $class,
        ?ActivityOptionsInterface $options = null,
    ): ActivityProxy {
        $activities = $this->services->activitiesReader->fromClass($class);

        if (isset($activities[0]) && $activities[0]->isLocalActivity() && !$options instanceof LocalActivityOptions) {
            throw new \RuntimeException("Local activity can be used only with LocalActivityOptions");
        }

        return new ActivityProxy(
            $class,
            $activities,
            $options ?? ActivityOptions::new(),
            $this,
            $this->callsInterceptor,
        );
    }

    /**
     * @template T of object
     * @param class-string<T> $class
     * @return NexusServiceProxy<T>
     */
    public function newNexusServiceStub(
        string $class,
        NexusOperationOptions $options,
    ): object {
        $prototype = $this->services->nexusServicesReader->fromClass($class);

        if ($options->service === '') {
            $options = $options->withService($prototype->getID());
        }

        return new NexusServiceProxy(
            $class,
            $prototype,
            $options,
            $this,
        );
    }

    public function newUntypedNexusServiceStub(
        NexusOperationOptions $options,
    ): NexusOperationStub {
        return new NexusOperationStub(
            $this->services->marshaller,
            $options,
            $this->getHeader(),
            $this->callsInterceptor,
        );
    }

    public function executeNexusOperation(
        string $operation,
        array $args = [],
        ?NexusOperationOptions $options = null,
        Type|string|\ReflectionClass|\ReflectionType|null $returnType = null,
    ): PromiseInterface {
        return $this
            ->newUntypedNexusServiceStub($options ?? NexusOperationOptions::new())
            ->executeAsync($operation, $args, $returnType);
    }

    public function timer($interval, ?TimerOptions $options = null): PromiseInterface
    {
        $dateInterval = DateInterval::parse($interval, DateInterval::FORMAT_SECONDS);

        return WorkflowPromise::of($this->callsInterceptor->with(
            fn(TimerInput $input): PromiseInterface => $this->request(
                new NewTimer(new AwaitOptions($input->interval, $options)),
            ),
            /** @see WorkflowOutboundCallsInterceptor::timer() */
            'timer',
        )(new TimerInput($dateInterval, $options)));
    }

    public function request(
        RequestInterface $request,
        bool $cancellable = true,
        bool $waitResponse = true,
    ): PromiseInterface {
        if ($this->evicted) {
            return self::inertPromise();
        }

        $this->assertWritable();
        $this->recordTrace();

        // Intercept workflow outbound calls
        return $this->requestInterceptor->with(
            function (RequestInterface $request) use ($waitResponse): PromiseInterface {
                $this->bindOutboundSerializationContext($request);

                if (!$waitResponse) {
                    $this->client->send($request);
                    return resolve(null);
                }

                return $this->client->request($request, $this);
            },
            /** @see WorkflowOutboundRequestInterceptor::handleOutboundRequest() */
            'handleOutboundRequest',
        )($request);
    }

    public function getStackTrace(): string
    {
        return StackRenderer::renderString($this->trace);
    }

    public function getEnhancedStackTrace(): EnhancedStackTrace
    {
        return StackRenderer::renderProto($this->trace);
    }

    public function allHandlersFinished(): bool
    {
        return !$this->handlers->hasRunningHandlers();
    }

    public function upsertMemo(array $values): void
    {
        $this->callsInterceptor->with(
            function (UpsertMemoInput $input): PromiseInterface {
                if ($input->memo === []) {
                    return resolve(null);
                }

                $result = $this->request(new UpsertMemo($input->memo), false, false);

                /** @psalm-suppress UnsupportedPropertyReferenceUsage $memo */
                $memo = &$this->input->info->memo;
                $memo ??= [];
                foreach ($input->memo as $name => $value) {
                    if ($value === null) {
                        unset($memo[$name]);
                        continue;
                    }

                    $memo[$name] = $value;
                }

                return $result;
            },
            /** @see WorkflowOutboundCallsInterceptor::upsertMemo() */
            'upsertMemo',
        )(new UpsertMemoInput($values));
    }

    public function upsertSearchAttributes(array $searchAttributes): void
    {
        $this->callsInterceptor->with(
            function (UpsertSearchAttributesInput $input): PromiseInterface {
                if ($input->searchAttributes === []) {
                    return resolve(null);
                }

                $result = $this->request(new UpsertSearchAttributes($input->searchAttributes), false, false);

                /** @psalm-suppress UnsupportedPropertyReferenceUsage $sa */
                $sa = &$this->input->info->searchAttributes;
                foreach ($input->searchAttributes as $name => $value) {
                    if ($value === null) {
                        unset($sa[$name]);
                        continue;
                    }

                    $sa[$name] = $value;
                }

                return $result;
            },
            /** @see WorkflowOutboundCallsInterceptor::upsertSearchAttributes() */
            'upsertSearchAttributes',
        )(new UpsertSearchAttributesInput($searchAttributes));
    }

    public function upsertTypedSearchAttributes(SearchAttributeUpdate ...$updates): void
    {
        $this->callsInterceptor->with(
            function (UpsertTypedSearchAttributesInput $input): PromiseInterface {
                if ($input->updates === []) {
                    return resolve(null);
                }

                $result = $this->request(new UpsertTypedSearchAttributes($input->updates), false, false);

                // Merge changes
                $tsa = $this->input->info->typedSearchAttributes;
                foreach ($input->updates as $update) {
                    if ($update instanceof SearchAttributeUpdate\ValueUnset) {
                        $tsa = $tsa->withoutValue($update->name);
                        continue;
                    }

                    if ($update instanceof SearchAttributeUpdate\ValueSet) {
                        $tsa = $tsa->withValue(
                            SearchAttributeKey::for($update->type, $update->name),
                            $update->value,
                        );
                    }
                }

                $this->input->info->typedSearchAttributes = $tsa;
                return $result;
            },
            /** @see WorkflowOutboundCallsInterceptor::upsertTypedSearchAttributes() */
            'upsertTypedSearchAttributes',
        )(new UpsertTypedSearchAttributesInput($updates));
    }

    public function await(callable|Mutex|PromiseInterface ...$conditions): PromiseInterface
    {
        return WorkflowPromise::of($this->callsInterceptor->with(
            fn(AwaitInput $input): PromiseInterface => $this->awaitRequest(...$input->conditions),
            /** @see WorkflowOutboundCallsInterceptor::await() */
            'await',
        )(new AwaitInput(\array_map(WorkflowPromise::unwrap(...), $conditions))));
    }

    public function awaitWithTimeout($intervalOrOptions, callable|Mutex|PromiseInterface ...$conditions): PromiseInterface
    {
        $options = $intervalOrOptions instanceof AwaitOptions
            ? $intervalOrOptions
            : AwaitOptions::new($intervalOrOptions);

        return WorkflowPromise::of($this->callsInterceptor->with(
            function (AwaitWithTimeoutInput $input): PromiseInterface {
                /** Bypassing {@see timer()} to acquire a timer request ID */
                $request = new NewTimer(new AwaitOptions($input->interval, $input->timerOptions));
                $requestId = $request->getID();
                $timer = $this->request($request);
                \assert($timer instanceof CompletableResultInterface);

                $cancelPendingTimer = function () use ($timer, $requestId): void {
                    if (!$timer->isComplete()) {
                        $this->request(new Cancel($requestId));
                    }
                };

                $onTimeout = static function () use ($timer, $cancelPendingTimer): bool {
                    $cancelPendingTimer();
                    return !$timer->isComplete();
                };

                if (FeatureFlags::$settleAwaitOnFirstSettledCondition) {
                    return $this->awaitRequest($timer, ...$input->conditions)
                        ->then(
                            $onTimeout,
                            static function (\Throwable $failure) use ($cancelPendingTimer): never {
                                $cancelPendingTimer();
                                throw $failure;
                            },
                        );
                }

                return $this->awaitRequest($timer, ...$input->conditions)->then($onTimeout);
            },
            /** @see WorkflowOutboundCallsInterceptor::awaitWithTimeout() */
            'awaitWithTimeout',
        )(new AwaitWithTimeoutInput(
            $options->interval,
            \array_map(WorkflowPromise::unwrap(...), $conditions),
            $options->options,
        )));
    }

    /**
     * Calculate unblocked conditions.
     */
    public function resolveConditions(): void
    {
        foreach ($this->awaits as $awaitsGroupId => $awaitsGroup) {
            foreach ($awaitsGroup as $i => [$condition, $deferred]) {
                if ($this->runReadOnly($condition)) {
                    unset($this->awaits[$awaitsGroupId][$i]);
                    Awaiter::enterSettle();
                    try {
                        $deferred->resolve(null);
                    } finally {
                        Awaiter::leave();
                    }
                    $this->resolveConditionGroup($awaitsGroupId);
                }
            }
        }
    }

    public function resolveConditionGroup(string $conditionGroupId): void
    {
        unset($this->awaits[$conditionGroupId]);
    }

    public function rejectConditionGroup(string $conditionGroupId): void
    {
        unset($this->awaits[$conditionGroupId]);
    }

    public function uuid(): PromiseInterface
    {
        return $this->sideEffect(static fn(): UuidInterface => \Ramsey\Uuid\Uuid::uuid4());
    }

    public function uuid4(): PromiseInterface
    {
        return $this->sideEffect(static fn(): UuidInterface => \Ramsey\Uuid\Uuid::uuid4());
    }

    public function uuid7(?\DateTimeInterface $dateTime = null): PromiseInterface
    {
        return $this->sideEffect(static fn(): UuidInterface => \Ramsey\Uuid\Uuid::uuid7($dateTime));
    }

    public function getLogger(): LoggerInterface
    {
        return $this->services->logger;
    }

    /**
     * @internal
     */
    public function getHandlerState(): HandlerState
    {
        return $this->handlers;
    }

    /**
     * @internal
     */
    #[\Override]
    public function destroy(): void
    {
        $this->awaits = [];
        $this->client->destroy();
        $this->queryDispatcher->destroy();
        $this->signalDispatcher->destroy();
        $this->updateDispatcher->destroy();
        $this->workflowInstance->destroy();
        unset($this->workflowInstance, $this->client);
    }

    public function getQueryDispatcher(): QueryDispatcher
    {
        return $this->queryDispatcher;
    }

    public function getSignalDispatcher(): SignalDispatcher
    {
        return $this->signalDispatcher;
    }

    public function getUpdateDispatcher(): UpdateDispatcher
    {
        return $this->updateDispatcher;
    }

    /**
     * Get the current details of the workflow execution.
     */
    public function getCurrentDetails(): ?string
    {
        return $this->currentDetails;
    }

    /**
     * Set the current details of the workflow execution.
     */
    public function setCurrentDetails(?string $details): void
    {
        $this->currentDetails = $details;
    }

    public function getSerializationContext(): WorkflowSerializationContext
    {
        return $this->serializationContext ??= WorkflowSerializationContext::fromInfo($this->getInfo());
    }

    public function generateChildWorkflowId(): string
    {
        return $this->getInfo()->execution->getRunID() . '_' . (++$this->childWorkflowSequence);
    }

    public function getDataConverter(): DataConverterInterface
    {
        return $this->services->dataConverter;
    }

    public function applySerializationContext(ValuesInterface $values): void
    {
        $values->setDataConverter($this->getDataConverter());
        $values->setSerializationContext($this->getSerializationContext());
    }

    protected static function inertPromise(): PromiseInterface
    {
        return new \React\Promise\Promise(static function (): void {});
    }

    protected function awaitRequest(callable|Mutex|PromiseInterface ...$conditions): PromiseInterface
    {
        if ($this->evicted) {
            return self::inertPromise();
        }

        $result = [];
        $conditionGroupId = null;
        $this->recordTrace();

        foreach ($conditions as $condition) {
            if ($condition instanceof Mutex) {
                $condition = static fn(): bool => !$condition->isLocked();
            }

            if (\is_callable($condition)) {
                $condition = $condition(...);
            }

            if ($condition instanceof \Closure) {
                $conditionGroupId ??= Uuid::v4();
                $callableResult = $this->runReadOnly(
                    static fn(): mixed => $condition($conditionGroupId),
                );
                if ($callableResult === true) {
                    $this->resolveConditionGroup($conditionGroupId);
                    return resolve(true);
                }
                $result[] = $this->addCondition($conditionGroupId, $condition);
                continue;
            }

            if ($condition instanceof PromiseInterface) {
                $result[] = WorkflowPromise::unwrap($condition);
            }
        }

        if ($result === []) {
            return reject(new LengthException('At least one condition is required to await.'));
        }

        if (\count($result) === 1) {
            return $result[0];
        }

        $conditionGroupId ??= Uuid::v4();
        $onResolved = function (mixed $result) use ($conditionGroupId): mixed {
            $this->resolveConditionGroup($conditionGroupId);
            return $result;
        };

        if (FeatureFlags::$settleAwaitOnFirstSettledCondition) {
            return WorkflowPromise::unwrap(Promise::race($result))->then(
                $onResolved,
                function (\Throwable $reason) use ($conditionGroupId): never {
                    $this->rejectConditionGroup($conditionGroupId);
                    throw $reason;
                },
            );
        }

        return WorkflowPromise::unwrap(Promise::any($result))->then(
            $onResolved,
            function (\Throwable $reason) use ($conditionGroupId): void {
                $this->rejectConditionGroup($conditionGroupId);
                // Throw the first reason
                // It need to avoid memory leak when the related workflow is destroyed
                if (\is_iterable($reason)) {
                    foreach ($reason as $exception) {
                        if ($exception instanceof \Throwable) {
                            throw $exception;
                        }
                    }
                }
            },
        );
    }

    /**
     * @param non-empty-string $conditionGroupId
     */
    protected function addCondition(string $conditionGroupId, callable $condition): PromiseInterface
    {
        $deferred = new Deferred();
        $this->awaits[$conditionGroupId][] = [$condition, $deferred];

        return $deferred->promise();
    }

    /**
     * Record last stack trace of the call.
     */
    protected function recordTrace(): void
    {
        if ($this->isReadonly()) {
            return;
        }

        $this->trace = \debug_backtrace(\DEBUG_BACKTRACE_IGNORE_ARGS);
    }

    private function bindOutboundSerializationContext(RequestInterface $request): void
    {
        $context = $this->resolveOutboundSerializationContext($request);
        if ($context === null) {
            return;
        }

        $request->getPayloads()->setSerializationContext($context);
    }

    private function resolveOutboundSerializationContext(RequestInterface $request): ?SerializationContext
    {
        if ($request instanceof CompleteWorkflow
            || $request instanceof SideEffect
            || $request instanceof ContinueAsNew
        ) {
            return $this->getSerializationContext();
        }

        $info = $this->getInfo();

        if ($request instanceof ExecuteActivity || $request instanceof ExecuteLocalActivity) {
            return new ActivitySerializationContext(
                namespace: $info->namespace,
                activityType: $request->getActivityName(),
                taskQueue: $request->getTaskQueue() ?? $info->taskQueue,
                workflowId: $info->execution->getID(),
                workflowType: $info->type->name,
                isLocal: $request instanceof ExecuteLocalActivity,
            );
        }

        if ($request instanceof ExecuteChildWorkflow) {
            $workflowId = $request->getWorkflowId();

            return $workflowId === null
                ? null
                : new WorkflowSerializationContext(
                    $request->getNamespace() !== '' ? $request->getNamespace() : $info->namespace,
                    $workflowId,
                );
        }

        if ($request instanceof SignalExternalWorkflow) {
            return new WorkflowSerializationContext(
                $request->getNamespace() !== '' ? $request->getNamespace() : $info->namespace,
                $request->getWorkflowId(),
            );
        }

        return null;
    }
}
