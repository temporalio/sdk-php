<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Internal\Client;

use Temporal\Api\Enums\V1\EventType;
use Temporal\Api\Enums\V1\HistoryEventFilterType;
use Temporal\Api\Enums\V1\RetryState;
use Temporal\Api\Enums\V1\TimeoutType;
use Temporal\Api\Errordetails\V1\QueryFailedFailure;
use Temporal\Api\History\V1\HistoryEvent;
use Temporal\Api\Query\V1\WorkflowQuery;
use Temporal\Api\Update\V1\Request as UpdateRequestMessage;
use Temporal\Api\Workflowservice\V1\DescribeWorkflowExecutionRequest;
use Temporal\Api\Workflowservice\V1\GetWorkflowExecutionHistoryRequest;
use Temporal\Api\Workflowservice\V1\QueryWorkflowRequest;
use Temporal\Api\Workflowservice\V1\RequestCancelWorkflowExecutionRequest;
use Temporal\Api\Workflowservice\V1\SignalWorkflowExecutionRequest;
use Temporal\Api\Workflowservice\V1\TerminateWorkflowExecutionRequest;
use Temporal\Api\Workflowservice\V1\UpdateWorkflowExecutionRequest;
use Temporal\Client\ClientOptions;
use Temporal\Client\GRPC\ServiceClientInterface;
use Temporal\Client\GRPC\StatusCode;
use Temporal\Client\Update\LifecycleStage;
use Temporal\Client\Update\UpdateHandle;
use Temporal\Client\Update\UpdateOptions;
use Temporal\Client\Update\WaitPolicy;
use Temporal\Client\Workflow\WorkflowExecutionDescription;
use Temporal\Client\WorkflowOptions;
use Temporal\Client\WorkflowStubInterface;
use Temporal\Common\Uuid;
use Temporal\DataConverter\DataConverterInterface;
use Temporal\DataConverter\EncodedValues;
use Temporal\DataConverter\ValuesInterface;
use Temporal\DataConverter\WorkflowSerializationContext;
use Temporal\Exception\Client\CanceledException;
use Temporal\Exception\Client\ServiceClientException;
use Temporal\Exception\Client\TimeoutException;
use Temporal\Exception\Client\WorkflowException;
use Temporal\Exception\Client\WorkflowFailedException;
use Temporal\Exception\Client\WorkflowNotFoundException;
use Temporal\Exception\Client\WorkflowQueryException;
use Temporal\Exception\Client\WorkflowQueryRejectedException;
use Temporal\Exception\Client\WorkflowServiceException;
use Temporal\Exception\Client\WorkflowUpdateRPCTimeoutOrCanceledException;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Exception\Failure\FailureConverter;
use Temporal\Exception\Failure\TerminatedFailure;
use Temporal\Exception\Failure\TimeoutFailure;
use Temporal\Exception\IllegalStateException;
use Temporal\Exception\WorkflowExecutionFailedException;
use Temporal\Interceptor\Header;
use Temporal\Interceptor\HeaderInterface;
use Temporal\Interceptor\WorkflowClient\CancelInput;
use Temporal\Interceptor\WorkflowClient\DescribeInput;
use Temporal\Interceptor\WorkflowClient\GetResultInput;
use Temporal\Interceptor\WorkflowClient\QueryInput;
use Temporal\Interceptor\WorkflowClient\SignalInput;
use Temporal\Interceptor\WorkflowClient\StartUpdateOutput;
use Temporal\Interceptor\WorkflowClient\TerminateInput;
use Temporal\Interceptor\WorkflowClient\UpdateInput;
use Temporal\Interceptor\WorkflowClientCallsInterceptor;
use Temporal\Internal\Interceptor\HeaderCarrier;
use Temporal\Internal\Interceptor\Pipeline;
use Temporal\Internal\Mapper\PendingActivityInfoMapper;
use Temporal\Internal\Mapper\WorkflowExecutionConfigMapper;
use Temporal\Internal\Mapper\WorkflowExecutionInfoMapper;
use Temporal\Workflow\WorkflowExecution;

/**
 * @template ReturnType
 * @implements WorkflowStubInterface<ReturnType>
 */
final class WorkflowStub implements WorkflowStubInterface, HeaderCarrier
{
    private const ERROR_WORKFLOW_NOT_STARTED = 'Method "%s" cannot be called because the workflow has not been started';

    private ?WorkflowExecution $execution = null;
    private ?WorkflowSerializationContext $serializationContext = null;
    private HeaderInterface $header;

    /**
     * @param Pipeline<WorkflowClientCallsInterceptor, void> $interceptors
     * @param non-empty-string|null $workflowType
     */
    public function __construct(
        private readonly ServiceClientInterface $serviceClient,
        private readonly ClientOptions $clientOptions,
        private readonly DataConverterInterface $converter,
        private readonly Pipeline $interceptors,
        private ?string $workflowType = null,
        private ?WorkflowOptions $options = null,
    ) {
        $this->header = Header::empty();
    }

    public function getWorkflowType(): ?string
    {
        return $this->workflowType;
    }

    public function getOptions(): ?WorkflowOptions
    {
        return $this->options;
    }

    public function getHeader(): HeaderInterface
    {
        return $this->header;
    }

    public function getExecution(): WorkflowExecution
    {
        $this->assertStarted(__FUNCTION__);

        return $this->execution;
    }

    /**
     * Connects stub to running workflow.
     */
    public function setExecution(WorkflowExecution $execution): void
    {
        $this->execution = $execution;
        $this->serializationContext = null;
    }

    public function hasExecution(): bool
    {
        return $this->execution !== null;
    }

    public function signal(string $name, ...$args): void
    {
        $this->assertStarted(__FUNCTION__);

        $request = new SignalWorkflowExecutionRequest();
        $request->setRequestId(Uuid::v4());
        $request->setIdentity($this->clientOptions->identity);
        $request->setNamespace($this->clientOptions->namespace);
        $serviceClient = $this->serviceClient;

        $signalArguments = EncodedValues::fromValues($args, $this->converter);
        $signalArguments->setSerializationContext($this->getSerializationContext());

        $converter = $this->converter;
        $this->interceptors->with(
            static function (SignalInput $input) use ($request, $serviceClient, $converter): void {
                $request->setWorkflowExecution($input->workflowExecution->toProtoWorkflowExecution());
                $request->setSignalName($input->signalName);

                if (!$input->arguments->isEmpty()) {
                    $request->setInput($input->arguments->toPayloads());
                }

                $header = $input->header;
                \assert($header instanceof Header);
                if ($header->getDataConverter() === null) {
                    $header->setDataConverter($converter);
                }
                if (!$header->isEmpty()) {
                    $request->setHeader($header->toHeader());
                }

                self::call(
                    static fn() => $serviceClient->SignalWorkflowExecution($request),
                    $input->workflowExecution,
                    $input->workflowType,
                );
            },
            /** @see WorkflowClientCallsInterceptor::signal() */
            'signal',
        )(new SignalInput(
            $this->getExecution(),
            $this->workflowType,
            $name,
            $signalArguments,
            Header::empty(),
        ));
    }

    public function query(string $name, ...$args): ?ValuesInterface
    {
        $this->assertStarted(__FUNCTION__);

        $serviceClient = $this->serviceClient;
        $clientOptions = $this->clientOptions;
        $converter = $this->converter;
        $context = $this->getSerializationContext();

        $queryArguments = EncodedValues::fromValues($args, $converter);
        $queryArguments->setSerializationContext($context);

        return $this->interceptors->with(
            static function (QueryInput $input) use ($serviceClient, $converter, $context, $clientOptions): ?EncodedValues {
                $request = new QueryWorkflowRequest();
                $request->setNamespace($clientOptions->namespace);
                $request->setQueryRejectCondition($clientOptions->queryRejectionCondition);
                $request->setExecution($input->workflowExecution->toProtoWorkflowExecution());

                $q = new WorkflowQuery();
                $q->setQueryType($input->queryType);

                if (!$input->arguments->isEmpty()) {
                    $q->setQueryArgs($input->arguments->toPayloads());
                }

                $header = $input->header;
                \assert($header instanceof Header);
                if ($header->getDataConverter() === null) {
                    $header->setDataConverter($converter);
                }
                if (!$header->isEmpty()) {
                    $q->setHeader($header->toHeader());
                }

                $request->setQuery($q);

                try {
                    $result = $serviceClient->QueryWorkflow($request);
                } catch (ServiceClientException $e) {
                    if ($e->getCode() === StatusCode::NOT_FOUND) {
                        throw new WorkflowNotFoundException(null, $input->workflowExecution, $input->workflowType, $e);
                    }

                    if ($e->getFailure(QueryFailedFailure::class) !== null) {
                        throw new WorkflowQueryException(null, $input->workflowExecution, $input->workflowType, $e);
                    }

                    throw new WorkflowServiceException(null, $input->workflowExecution, $input->workflowType, $e);
                } catch (\Throwable $e) {
                    throw new WorkflowServiceException(null, $input->workflowExecution, $input->workflowType, $e);
                }

                if (!$result->hasQueryRejected()) {
                    if (!$result->hasQueryResult()) {
                        return null;
                    }

                    $queryResult = EncodedValues::fromPayloads($result->getQueryResult(), $converter);
                    $queryResult->setSerializationContext($context);

                    return $queryResult;
                }

                throw new WorkflowQueryRejectedException(
                    $input->workflowExecution,
                    $input->workflowType,
                    $clientOptions->queryRejectionCondition,
                    $result->getQueryRejected()->getStatus(),
                    null,
                );
            },
            /** @see WorkflowClientCallsInterceptor::query() */
            'query',
        )(new QueryInput(
            $this->getExecution(),
            $this->workflowType,
            $name,
            $queryArguments,
            Header::empty(),
        ));
    }

    public function update(string $name, ...$args): ?ValuesInterface
    {
        $options = UpdateOptions::new($name)
            ->withUpdateName($name)
            ->withWaitPolicy(WaitPolicy::new()->withLifecycleStage(LifecycleStage::StageCompleted));
        return $this->startUpdate($options, ...$args)->getEncodedValues();
    }

    public function startUpdate(string|UpdateOptions $nameOrOptions, ...$args): UpdateHandle
    {
        $nameOrOptions = \is_string($nameOrOptions)
            ? UpdateOptions::new($nameOrOptions)
                ->withWaitPolicy(WaitPolicy::new()->withLifecycleStage(LifecycleStage::StageAccepted))
            : $nameOrOptions;
        $this->assertStarted(__FUNCTION__);

        $serviceClient = $this->serviceClient;
        $converter = $this->converter;
        $context = $this->getSerializationContext();
        $clientOptions = $this->clientOptions;

        $updateArguments = EncodedValues::fromValues($args, $converter);
        $updateArguments->setSerializationContext($context);

        /**
         * @var StartUpdateOutput $result
         * @var UpdateInput $updateInput
         */
        $result = $this->interceptors->with(
            static function (
                UpdateInput $input,
            ) use (&$updateInput, $serviceClient, $converter, $context, $clientOptions): StartUpdateOutput {
                $updateInput = $input;
                $request = (new UpdateWorkflowExecutionRequest())
                    ->setNamespace($clientOptions->namespace)
                    ->setWorkflowExecution($input->workflowExecution->toProtoWorkflowExecution())
                    ->setRequest($r = new UpdateRequestMessage())
                    ->setWaitPolicy(
                        (new \Temporal\Api\Update\V1\WaitPolicy())
                            ->setLifecycleStage($input->waitPolicy->lifecycleStage->value),
                    )
                    ->setFirstExecutionRunId($input->firstExecutionRunId)
                ;

                // Configure Meta
                $meta = new \Temporal\Api\Update\V1\Meta();
                $meta->setIdentity($clientOptions->identity);
                $meta->setUpdateId($input->updateId);
                $r->setMeta($meta);

                // Configure update Input
                $i = new \Temporal\Api\Update\V1\Input();
                $i->setName($input->updateName);
                $input->arguments->setDataConverter($converter);
                $input->arguments->setSerializationContext($context);
                $input->arguments->isEmpty() or $i->setArgs($input->arguments->toPayloads());
                $header = $input->header;
                \assert($header instanceof Header);
                if ($header->getDataConverter() === null) {
                    $header->setDataConverter($converter);
                }
                $header->isEmpty() or $i->setHeader($header->toHeader());
                $r->setInput($i);

                try {
                    $result = $serviceClient->UpdateWorkflowExecution($request);
                } catch (ServiceClientException $e) {
                    if ($e->getCode() === StatusCode::NOT_FOUND) {
                        throw new WorkflowNotFoundException(null, $input->workflowExecution, $input->workflowType, $e);
                    }

                    throw WorkflowServiceException::withoutMessage($input->workflowExecution, $input->workflowType, $e);
                } catch (TimeoutException|CanceledException $e) {
                    throw WorkflowUpdateRPCTimeoutOrCanceledException::fromTimeoutOrCanceledException($e);
                } catch (\Throwable $e) {
                    throw new WorkflowServiceException(null, $input->workflowExecution, $input->workflowType, $e);
                }

                return (new \Temporal\Internal\Client\ResponseToResultMapper($converter))
                    ->mapUpdateWorkflowResponse(
                        $result,
                        $input->updateName,
                        $input->workflowType,
                        $input->workflowExecution,
                        $clientOptions->namespace,
                    );
            },
            /** @see WorkflowClientCallsInterceptor::update() */
            'update',
        )(new UpdateInput(
            workflowExecution: $this->getExecution(),
            workflowType: $this->workflowType,
            updateName: $nameOrOptions->updateName,
            arguments: $updateArguments,
            header: Header::empty(),
            waitPolicy: $nameOrOptions->waitPolicy,
            updateId: $nameOrOptions->updateId ?? Uuid::v4(),
            firstExecutionRunId: $nameOrOptions->firstExecutionRunId ?? '',
            resultType: $nameOrOptions->resultType,
        ));

        return new UpdateHandle(
            client: $this->serviceClient,
            clientOptions: $clientOptions,
            converter: $this->converter,
            execution: $result->getReference()->workflowExecution,
            workflowType: $updateInput->workflowType,
            updateName: $updateInput->updateName,
            resultType: $updateInput->resultType,
            updateId: $result->getReference()->updateId,
            result: $result->getResult(),
        );
    }

    public function getUpdateHandle(string $updateId, mixed $resultType = null): UpdateHandle
    {
        return new UpdateHandle(
            client: $this->serviceClient,
            clientOptions: $this->clientOptions,
            converter: $this->converter,
            execution: $this->getExecution(),
            workflowType: $this->workflowType,
            updateName: '',
            resultType: $resultType,
            updateId: $updateId,
            result: null,
        );
    }

    public function cancel(?string $reason = null): void
    {
        $this->assertStarted(__FUNCTION__);

        $serviceClient = $this->serviceClient;
        $clientOptions = $this->clientOptions;
        $workflowType = $this->workflowType;

        $this->interceptors->with(
            static function (CancelInput $input) use ($serviceClient, $clientOptions, $workflowType): void {
                $request = new RequestCancelWorkflowExecutionRequest();
                $request->setRequestId(Uuid::v4());
                $request->setIdentity($clientOptions->identity);
                $request->setNamespace($clientOptions->namespace);
                $request->setWorkflowExecution($input->workflowExecution->toProtoWorkflowExecution());
                if ($input->reason !== null) {
                    $request->setReason($input->reason);
                }

                self::call(
                    static fn() => $serviceClient->RequestCancelWorkflowExecution($request),
                    $input->workflowExecution,
                    $workflowType,
                );
            },
            /** @see WorkflowClientCallsInterceptor::cancel() */
            'cancel',
        )(new CancelInput(
            $this->getExecution(),
            $reason,
        ));
    }

    public function terminate(string $reason, array $details = []): void
    {
        $this->assertStarted(__FUNCTION__);

        $serviceClient = $this->serviceClient;
        $clientOptions = $this->clientOptions;
        $converter = $this->converter;
        $context = $this->getSerializationContext();
        $workflowType = $this->workflowType;

        $this->interceptors->with(
            static function (
                TerminateInput $input,
            ) use ($serviceClient, $clientOptions, $details, $converter, $context, $workflowType): void {
                $request = new TerminateWorkflowExecutionRequest();
                $request->setNamespace($clientOptions->namespace);
                $request->setIdentity($clientOptions->identity);
                $request->setWorkflowExecution($input->workflowExecution->toProtoWorkflowExecution());
                $request->setReason($input->reason);

                if ($details !== []) {
                    $values = EncodedValues::fromValues($details, $converter);
                    $values->setSerializationContext($context);
                    $request->setDetails($values->toPayloads());
                }

                self::call(
                    static fn() => $serviceClient->TerminateWorkflowExecution($request),
                    $input->workflowExecution,
                    $workflowType,
                );
            },
            /** @see WorkflowClientCallsInterceptor::terminate() */
            'terminate',
        )(new TerminateInput(
            $this->getExecution(),
            $reason,
        ));
    }

    /**
     * @param null|mixed $type
     * @throws \Throwable
     */
    public function getResult($type = null, ?int $timeout = null): mixed
    {
        /** @var ValuesInterface|null $result */
        $result = $this->interceptors->with(
            function (GetResultInput $input): ?EncodedValues {
                try {
                    return $this->fetchResult($input->timeout);
                } catch (TimeoutException | IllegalStateException $e) {
                    throw $e;
                } catch (\Throwable $e) {
                    throw $this->mapWorkflowFailureToException($e);
                }
            },
            /** @see WorkflowClientCallsInterceptor::getResult() */
            'getResult',
        )(new GetResultInput(
            $this->getExecution(),
            $this->workflowType,
            $timeout,
            $type,
        ));

        if ($result === null || $result->count() === 0) {
            return null;
        }

        return $result->getValue(0, $type);
    }

    public function describe(): WorkflowExecutionDescription
    {
        $this->assertStarted(__FUNCTION__);

        return $this->interceptors->with(
            function (DescribeInput $input): WorkflowExecutionDescription {
                $request = new DescribeWorkflowExecutionRequest();
                $request->setNamespace($input->namespace);
                $request->setExecution($input->workflowExecution->toProtoWorkflowExecution());

                $response = self::call(
                    fn() => $this->serviceClient->DescribeWorkflowExecution($request),
                    $input->workflowExecution,
                    $this->workflowType,
                );

                $activityMapper = new PendingActivityInfoMapper(
                    $this->converter,
                    $input->namespace,
                    $this->getExecution()->getID(),
                    $response->getWorkflowExecutionInfo()?->getType()?->getName(),
                );
                $pendingActivities = [];
                /** @psalm-suppress TooManyTemplateParams */
                foreach ($response->getPendingActivities() as $pendingActivity) {
                    $pendingActivities[] = $activityMapper->fromMessage($pendingActivity);
                }

                /** @psalm-suppress PossiblyNullArgument */
                return new WorkflowExecutionDescription(
                    config: (new WorkflowExecutionConfigMapper($this->converter))
                        ->fromMessage($response->getExecutionConfig()),
                    info: (new WorkflowExecutionInfoMapper($this->converter, $this->getSerializationContext()))
                        ->fromMessage($response->getWorkflowExecutionInfo()),
                    pendingActivities: $pendingActivities,
                );
            },
            /** @see WorkflowClientCallsInterceptor::describe() */
            'describe',
        )(new DescribeInput(
            $this->execution,
            $this->clientOptions->namespace,
        ));
    }

    /**
     * @template T
     * @param \Closure(): T $call
     * @return T
     */
    private static function call(\Closure $call, WorkflowExecution $execution, ?string $workflowType): mixed
    {
        try {
            return $call();
        } catch (ServiceClientException $e) {
            if ($e->getCode() === StatusCode::NOT_FOUND) {
                throw WorkflowNotFoundException::withoutMessage($execution, $workflowType, $e);
            }

            throw WorkflowServiceException::withoutMessage($execution, $workflowType, $e);
        }
    }

    private function getSerializationContext(): WorkflowSerializationContext
    {
        return $this->serializationContext ??= new WorkflowSerializationContext(
            $this->clientOptions->namespace,
            $this->getExecution()->getID(),
        );
    }

    /**
     * @psalm-assert !null $this->execution
     */
    private function assertStarted(string $method): void
    {
        if ($this->execution !== null) {
            return;
        }

        throw new IllegalStateException(\sprintf(self::ERROR_WORKFLOW_NOT_STARTED, $method));
    }

    /**
     * @throws \ErrorException
     */
    private function fetchResult(?int $timeout = null): ?EncodedValues
    {
        $this->assertStarted(__FUNCTION__);

        $closeEvent = $this->getCloseEvent($timeout);

        switch ($closeEvent->getEventType()) {
            case EventType::EVENT_TYPE_WORKFLOW_EXECUTION_COMPLETED:
                $attr = $closeEvent->getWorkflowExecutionCompletedEventAttributes();

                if (!$attr->hasResult()) {
                    return null;
                }

                $result = EncodedValues::fromPayloads($attr->getResult(), $this->converter);
                $result->setSerializationContext($this->getSerializationContext());

                return $result;
            case EventType::EVENT_TYPE_WORKFLOW_EXECUTION_FAILED:
                $attr = $closeEvent->getWorkflowExecutionFailedEventAttributes();

                throw new WorkflowExecutionFailedException(
                    $attr->getFailure(),
                    $closeEvent->getTaskId(),
                    $attr->getRetryState(),
                );

            case EventType::EVENT_TYPE_WORKFLOW_EXECUTION_CANCELED:
                $attr = $closeEvent->getWorkflowExecutionCanceledEventAttributes();

                $details = $attr->hasDetails()
                    ? EncodedValues::fromPayloads($attr->getDetails(), $this->converter)
                    : EncodedValues::fromValues([], $this->converter);
                $details->setSerializationContext($this->getSerializationContext());

                throw new WorkflowFailedException(
                    $this->execution,
                    $this->workflowType,
                    0,
                    RetryState::RETRY_STATE_NON_RETRYABLE_FAILURE,
                    new CanceledFailure(
                        'Workflow canceled',
                        $details,
                        null,
                    ),
                );
            case EventType::EVENT_TYPE_WORKFLOW_EXECUTION_TERMINATED:
                $attr = $closeEvent->getWorkflowExecutionTerminatedEventAttributes();

                throw new WorkflowFailedException(
                    $this->execution,
                    $this->workflowType,
                    0,
                    RetryState::RETRY_STATE_NON_RETRYABLE_FAILURE,
                    new TerminatedFailure($attr->getReason()),
                );

            case EventType::EVENT_TYPE_WORKFLOW_EXECUTION_TIMED_OUT:
                $attr = $closeEvent->getWorkflowExecutionTimedOutEventAttributes();

                throw new WorkflowFailedException(
                    $this->execution,
                    $this->workflowType,
                    0,
                    $attr->getRetryState(),
                    new TimeoutFailure(
                        '',
                        EncodedValues::empty(),
                        TimeoutType::TIMEOUT_TYPE_START_TO_CLOSE,
                    ),
                );

            default:
                throw new \RuntimeException(
                    'Workflow end state is not completed: ' . $closeEvent->serializeToJsonString(),
                );
        }
    }

    /**
     * @throws \ErrorException
     */
    private function getCloseEvent(?int $timeout = null): HistoryEvent
    {
        $historyRequest = new GetWorkflowExecutionHistoryRequest();
        $historyRequest
            ->setNamespace($this->clientOptions->namespace)
            ->setWaitNewEvent(true)
            ->setHistoryEventFilterType(HistoryEventFilterType::HISTORY_EVENT_FILTER_TYPE_CLOSE_EVENT)
            ->setExecution($this->execution->toProtoWorkflowExecution());

        $deadline = $timeout === null ? null : new \DateTimeImmutable("+{$timeout} seconds");
        $context = $deadline === null ? null : $this->serviceClient->getContext()->withDeadline($deadline);

        do {
            $response = $this->serviceClient->GetWorkflowExecutionHistory($historyRequest, $context);

            $history = $response->getHistory();
            if ($history === null) {
                continue;
            }

            $events = $history->getEvents();
            /** @var \ArrayAccess<int,mixed> $events */
            if (!$events->offsetExists(0)) {
                continue;
            }

            /** @var HistoryEvent $closeEvent */
            $closeEvent = $events->offsetGet(0);

            $newRunId = match ($closeEvent->getEventType()) {
                EventType::EVENT_TYPE_WORKFLOW_EXECUTION_COMPLETED => $closeEvent
                    ->getWorkflowExecutionCompletedEventAttributes()->getNewExecutionRunId(),
                EventType::EVENT_TYPE_WORKFLOW_EXECUTION_CONTINUED_AS_NEW => $closeEvent
                    ->getWorkflowExecutionContinuedAsNewEventAttributes()->getNewExecutionRunId(),
                EventType::EVENT_TYPE_WORKFLOW_EXECUTION_FAILED => $closeEvent
                    ->getWorkflowExecutionFailedEventAttributes()->getNewExecutionRunId(),
                EventType::EVENT_TYPE_WORKFLOW_EXECUTION_TIMED_OUT => $closeEvent
                    ->getWorkflowExecutionTimedOutEventAttributes()->getNewExecutionRunId(),
                default => '',
            };

            if ($newRunId !== '') {
                $this->execution = new WorkflowExecution(
                    $this->execution->getID(),
                    $newRunId,
                );

                $historyRequest->setExecution($this->execution->toProtoWorkflowExecution());
                continue;
            }

            return $closeEvent;
        } while ($deadline === null || new \DateTimeImmutable() < $deadline);

        throw new TimeoutException('Unable to wait for workflow completion, deadline reached');
    }

    private function mapWorkflowFailureToException(\Throwable $failure): \Throwable
    {
        switch (true) {
            case $failure instanceof WorkflowExecutionFailedException:
                $cause = FailureConverter::mapFailureToException(
                    $failure->getFailure(),
                    $this->converter,
                    $this->getSerializationContext(),
                );

                return new WorkflowFailedException(
                    $this->execution,
                    $this->workflowType,
                    $failure->getWorkflowTaskCompletedEventId(),
                    $failure->getRetryState(),
                    $cause,
                );

            case $failure instanceof ServiceClientException:
                if ($failure->getStatus()->getCode() === StatusCode::NOT_FOUND) {
                    return new WorkflowNotFoundException(
                        null,
                        $this->execution,
                        $this->workflowType,
                        $failure,
                    );
                }

                return new WorkflowServiceException(
                    null,
                    $this->execution,
                    $this->workflowType,
                    $failure,
                );

            case $failure instanceof CanceledFailure || $failure instanceof WorkflowException:
                return $failure;

            default:
                return new WorkflowServiceException(
                    null,
                    $this->execution,
                    $this->workflowType,
                    $failure,
                );
        }
    }
}
