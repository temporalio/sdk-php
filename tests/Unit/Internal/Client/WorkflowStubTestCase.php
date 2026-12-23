<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Client;

use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\MockObject\MockObject;
use PHPUnit\Framework\TestCase;
use Temporal\Api\Enums\V1\EventType;
use Temporal\Api\Failure\V1\ApplicationFailureInfo;
use Temporal\Api\Failure\V1\Failure;
use Temporal\Api\History\V1\History;
use Temporal\Api\History\V1\HistoryEvent;
use Temporal\Api\History\V1\WorkflowExecutionCompletedEventAttributes;
use Temporal\Api\History\V1\WorkflowExecutionContinuedAsNewEventAttributes;
use Temporal\Api\History\V1\WorkflowExecutionFailedEventAttributes;
use Temporal\Api\History\V1\WorkflowExecutionTimedOutEventAttributes;
use Temporal\Api\Workflowservice\V1\GetWorkflowExecutionHistoryRequest;
use Temporal\Api\Workflowservice\V1\GetWorkflowExecutionHistoryResponse;
use Temporal\Api\Workflowservice\V1\RequestCancelWorkflowExecutionRequest;
use Temporal\Api\Workflowservice\V1\RequestCancelWorkflowExecutionResponse;
use Temporal\Client\ClientOptions;
use Temporal\Client\Common\RpcRetryOptions;
use Temporal\Client\GRPC\Context;
use Temporal\Client\GRPC\ContextInterface;
use Temporal\Client\GRPC\ServiceClientInterface;
use Temporal\Client\GRPC\StatusCode;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\EncodedValues;
use Temporal\Exception\Client\ServiceClientException;
use Temporal\Exception\Client\TimeoutException;
use Temporal\Exception\Client\WorkflowFailedException;
use Temporal\Exception\Client\WorkflowNotFoundException;
use Temporal\Exception\Client\WorkflowServiceException;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Interceptor\WorkflowClientCallsInterceptor;
use Temporal\Internal\Client\WorkflowStub;
use Temporal\Tests\Fixtures\PipelineProvider;
use Temporal\Workflow\WorkflowExecution;

/**
 * @internal
 */
#[CoversClass(\Temporal\Internal\Client\WorkflowStub::class)]
final class WorkflowStubTestCase extends TestCase
{
    private WorkflowStub $workflowStub;
    /** @var MockObject|ServiceClientInterface */
    private $serviceClient;
    private ContextInterface $clientContext;
    /** @var list<string> */
    private array $polledRunIds = [];
    /** @var list<ContextInterface|null> */
    private array $polledContexts = [];

    protected function setUp(): void
    {
        $this->clientContext = Context::default();
        $this->serviceClient = $this->createMock(ServiceClientInterface::class);
        $this->serviceClient->method('getContext')->willReturnCallback(fn(): ContextInterface => $this->clientContext);
        $this->workflowStub = new WorkflowStub(
            $this->serviceClient,
            new ClientOptions(),
            DataConverter::createDefault(),
            (new PipelineProvider([]))->getPipeline(WorkflowClientCallsInterceptor::class),
        );
        $this->workflowStub->setExecution(new WorkflowExecution('workflow-id', 'first-run'));
    }

    public function testSignalThrowsWorkflowNotFoundException(): void
    {
        $this->serviceClient
            ->expects(static::once())
            ->method('SignalWorkflowExecution')
            ->willThrowException(self::serviceException(StatusCode::NOT_FOUND));

        static::expectException(WorkflowNotFoundException::class);

        $this->workflowStub->signal('signalName');
    }

    public function testSignalThrowsWorkflowServiceException(): void
    {
        $this->serviceClient
            ->expects(static::once())
            ->method('SignalWorkflowExecution')
            ->willThrowException(self::serviceException(StatusCode::INTERNAL));

        static::expectException(WorkflowServiceException::class);

        $this->workflowStub->signal('signalName');
    }

    public function testCancelMapsServiceErrors(): void
    {
        $this->assertServiceErrorsAreMapped(
            'RequestCancelWorkflowExecution',
            fn() => $this->workflowStub->cancel(),
        );
    }

    public function testTerminateMapsServiceErrors(): void
    {
        $this->assertServiceErrorsAreMapped(
            'TerminateWorkflowExecution',
            fn() => $this->workflowStub->terminate('reason'),
        );
    }

    public function testDescribeMapsServiceErrors(): void
    {
        $this->assertServiceErrorsAreMapped(
            'DescribeWorkflowExecution',
            fn() => $this->workflowStub->describe(),
        );
    }

    public function testEmptyHistoryContinuesWaitingForHistoryEvents(): void
    {
        $this->pollHistory(
            new GetWorkflowExecutionHistoryResponse(),
            self::closeResponse(EventType::EVENT_TYPE_WORKFLOW_EXECUTION_COMPLETED, result: 'hello'),
        );

        $this->assertSame('hello', $this->workflowStub->getResult());
    }

    public function testCloseEventReceivedAtDeadlineIsReturned(): void
    {
        $this->pollHistory(self::closeResponse(EventType::EVENT_TYPE_WORKFLOW_EXECUTION_COMPLETED, result: 'hello'));

        $this->assertSame('hello', $this->workflowStub->getResult(timeout: 0));
    }

    public function testEmptyHistoryAtDeadlineThrowsTimeoutException(): void
    {
        $this->pollHistory(new GetWorkflowExecutionHistoryResponse());

        static::expectException(TimeoutException::class);

        $this->workflowStub->getResult(timeout: 0);
    }

    public function testEmptyHistoryAfterThePositiveTimeoutThrowsTimeoutException(): void
    {
        $this->serviceClient
            ->expects(static::once())
            ->method('GetWorkflowExecutionHistory')
            ->willReturnCallback(
                static function (mixed $request, ContextInterface $context): GetWorkflowExecutionHistoryResponse {
                    \time_sleep_until((float) $context->getDeadline()->format('U.u') + 0.001);
                    return new GetWorkflowExecutionHistoryResponse();
                },
            );

        static::expectException(TimeoutException::class);

        $this->workflowStub->getResult(timeout: 1);
    }

    public function testTimeoutKeepsTheContextOfTheClient(): void
    {
        $retryOptions = RpcRetryOptions::new();
        $this->clientContext = Context::default()
            ->withMetadata(['x-client' => ['value']])
            ->withRetryOptions($retryOptions);
        $this->pollHistory(self::closeResponse(EventType::EVENT_TYPE_WORKFLOW_EXECUTION_COMPLETED));

        $this->workflowStub->getResult(timeout: 60);

        $this->assertSame(['x-client' => ['value']], $this->polledContexts[0]->getMetadata());
        $this->assertSame($retryOptions, $this->polledContexts[0]->getRetryOptions());
    }

    public static function retryCloseEvents(): iterable
    {
        yield 'failed' => [EventType::EVENT_TYPE_WORKFLOW_EXECUTION_FAILED];
        yield 'timed out' => [EventType::EVENT_TYPE_WORKFLOW_EXECUTION_TIMED_OUT];
    }

    public static function nextRunCloseEvents(): iterable
    {
        yield 'continued as new' => [EventType::EVENT_TYPE_WORKFLOW_EXECUTION_CONTINUED_AS_NEW];
        yield from self::retryCloseEvents();
        yield 'cron completed' => [EventType::EVENT_TYPE_WORKFLOW_EXECUTION_COMPLETED];
    }

    #[DataProvider('nextRunCloseEvents')]
    public function testResultFollowsTheNextRun(int $eventType): void
    {
        $this->pollHistory(
            self::closeResponse($eventType, nextRunId: 'next-run'),
            self::closeResponse(EventType::EVENT_TYPE_WORKFLOW_EXECUTION_COMPLETED, result: 'next run result'),
        );

        $this->assertSame('next run result', $this->workflowStub->getResult());
        $this->assertSame(['first-run', 'next-run'], $this->polledRunIds);
        $this->assertSame('next-run', $this->workflowStub->getExecution()->getRunID());
    }

    #[DataProvider('nextRunCloseEvents')]
    public function testNextRunKeepsTheDeadlineOfTheFirstPoll(int $eventType): void
    {
        $this->pollHistory(
            self::closeResponse($eventType, nextRunId: 'next-run'),
            self::closeResponse(EventType::EVENT_TYPE_WORKFLOW_EXECUTION_COMPLETED),
        );

        $this->workflowStub->getResult(timeout: 60);

        $deadline = $this->polledContexts[0]->getDeadline();
        $this->assertSame($deadline, $this->polledContexts[1]->getDeadline());
        $this->assertEqualsWithDelta(\microtime(true) + 60, (float) $deadline->format('U.u'), 5.0);
    }

    #[DataProvider('retryCloseEvents')]
    public function testResultWithoutRetryRunThrowsWorkflowFailedException(int $eventType): void
    {
        $this->pollHistory(self::closeResponse($eventType));

        $this->expectException(WorkflowFailedException::class);

        $this->workflowStub->getResult();
    }

    public function testResultOfFailureWithoutKnownInfoThrowsWorkflowFailedException(): void
    {
        $this->pollHistory(self::closeResponse(
            EventType::EVENT_TYPE_WORKFLOW_EXECUTION_FAILED,
            failure: (new Failure())->setMessage('failure message'),
        ));

        try {
            $this->workflowStub->getResult();
            self::fail('The failed workflow must throw an exception.');
        } catch (WorkflowFailedException $exception) {
            $previous = $exception->getPrevious();
            self::assertInstanceOf(ApplicationFailure::class, $previous);
            self::assertSame('failure message', $previous->getOriginalMessage());
            self::assertSame('UnknownFailure: failure message', $previous->getMessage());
        }
    }

    public function testCancelSendsReason(): void
    {
        $this->serviceClient
            ->expects(static::once())
            ->method('RequestCancelWorkflowExecution')
            ->with(static::callback(
                static fn(RequestCancelWorkflowExecutionRequest $request): bool
                    => $request->getReason() === 'operator asked',
            ))
            ->willReturn(new RequestCancelWorkflowExecutionResponse());

        $this->workflowStub->cancel('operator asked');
    }

    public function testCancelWithoutReasonSendsEmptyReason(): void
    {
        $this->serviceClient
            ->expects(static::once())
            ->method('RequestCancelWorkflowExecution')
            ->with(static::callback(
                static fn(RequestCancelWorkflowExecutionRequest $request): bool
                    => $request->getReason() === '',
            ))
            ->willReturn(new RequestCancelWorkflowExecutionResponse());

        $this->workflowStub->cancel();
    }

    private function assertServiceErrorsAreMapped(string $rpc, \Closure $call): void
    {
        $notFound = self::serviceException(StatusCode::NOT_FOUND);
        $internal = self::serviceException(StatusCode::INTERNAL);
        $exceptions = [$notFound, $internal];
        $this->serviceClient
            ->expects(static::exactly(2))
            ->method($rpc)
            ->willReturnCallback(static function () use (&$exceptions): never {
                throw \array_shift($exceptions);
            });

        try {
            $call();
            static::fail('WorkflowNotFoundException expected');
        } catch (WorkflowNotFoundException $e) {
            static::assertSame($notFound, $e->getPrevious());
        }

        try {
            $call();
            static::fail('WorkflowServiceException expected');
        } catch (WorkflowServiceException $e) {
            static::assertSame(WorkflowServiceException::class, $e::class);
            static::assertSame($internal, $e->getPrevious());
        }
    }

    private function pollHistory(GetWorkflowExecutionHistoryResponse ...$responses): void
    {
        $this->serviceClient
            ->expects(static::exactly(\count($responses)))
            ->method('GetWorkflowExecutionHistory')
            ->willReturnCallback(function (
                GetWorkflowExecutionHistoryRequest $request,
                ?ContextInterface $context,
            ) use (&$responses): GetWorkflowExecutionHistoryResponse {
                self::assertSame('workflow-id', $request->getExecution()->getWorkflowId());
                $this->polledRunIds[] = $request->getExecution()->getRunId();
                $this->polledContexts[] = $context;
                return \array_shift($responses);
            });
    }

    private static function closeResponse(
        int $eventType,
        string $nextRunId = '',
        ?string $result = null,
        ?Failure $failure = null,
    ): GetWorkflowExecutionHistoryResponse {
        $event = (new HistoryEvent())->setEventType($eventType);
        match ($eventType) {
            EventType::EVENT_TYPE_WORKFLOW_EXECUTION_COMPLETED => $event->setWorkflowExecutionCompletedEventAttributes(
                (new WorkflowExecutionCompletedEventAttributes())
                    ->setNewExecutionRunId($nextRunId)
                    ->setResult($result === null ? null : EncodedValues::fromValues([$result], DataConverter::createDefault())->toPayloads()),
            ),
            EventType::EVENT_TYPE_WORKFLOW_EXECUTION_CONTINUED_AS_NEW => $event
                ->setWorkflowExecutionContinuedAsNewEventAttributes(
                    (new WorkflowExecutionContinuedAsNewEventAttributes())->setNewExecutionRunId($nextRunId),
                ),
            EventType::EVENT_TYPE_WORKFLOW_EXECUTION_FAILED => $event->setWorkflowExecutionFailedEventAttributes(
                (new WorkflowExecutionFailedEventAttributes())
                    ->setNewExecutionRunId($nextRunId)
                    ->setFailure(
                        $failure ?? (new Failure())->setMessage('Attempt failed')
                            ->setApplicationFailureInfo(new ApplicationFailureInfo()),
                    ),
            ),
            EventType::EVENT_TYPE_WORKFLOW_EXECUTION_TIMED_OUT => $event->setWorkflowExecutionTimedOutEventAttributes(
                (new WorkflowExecutionTimedOutEventAttributes())->setNewExecutionRunId($nextRunId),
            ),
        };

        return (new GetWorkflowExecutionHistoryResponse())->setHistory((new History())->setEvents([$event]));
    }

    private static function serviceException(int $code): ServiceClientException
    {
        $status = new \stdClass();
        $status->details = 'status details';
        $status->code = $code;

        return new ServiceClientException($status);
    }
}
