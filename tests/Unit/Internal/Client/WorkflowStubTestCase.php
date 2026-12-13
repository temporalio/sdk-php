<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Client;

use Temporal\Api\Common\V1\Payload;
use Temporal\Api\Common\V1\Payloads;
use Temporal\Api\Enums\V1\EventType;
use Temporal\Api\History\V1\History;
use Temporal\Api\History\V1\HistoryEvent;
use Temporal\Api\History\V1\WorkflowExecutionCompletedEventAttributes;
use Temporal\Api\History\V1\WorkflowExecutionContinuedAsNewEventAttributes;
use Temporal\Api\Workflowservice\V1\GetWorkflowExecutionHistoryResponse;
use Temporal\Client\ClientOptions;
use Temporal\Client\Common\RpcRetryOptions;
use Temporal\Client\GRPC\Context;
use Temporal\Client\GRPC\ContextInterface;
use Temporal\Client\GRPC\ServiceClientInterface;
use Temporal\Client\GRPC\StatusCode;
use Temporal\DataConverter\DataConverterInterface;
use Temporal\Exception\Client\ServiceClientException;
use Temporal\Exception\Client\TimeoutException;
use Temporal\Exception\Client\WorkflowNotFoundException;
use Temporal\Exception\Client\WorkflowServiceException;
use Temporal\Interceptor\WorkflowClientCallsInterceptor;
use Temporal\Internal\Client\WorkflowStub;
use Temporal\Tests\Fixtures\PipelineProvider;
use Temporal\Workflow\WorkflowExecution;

/**
 * @internal
 */
#[\Testo\Codecov\Covers(\Temporal\Internal\Client\WorkflowStub::class)]
final class WorkflowStubTestCase
{
    private WorkflowStub $workflowStub;
    /** @var MockObject|ServiceClientInterface */
    private $serviceClient;

    #[\Testo\Lifecycle\BeforeTest]
    protected function setUp(): void
    {
        $this->serviceClient = \JMac\Testing\Double::for(ServiceClientInterface::class);
        $this->workflowStub = new WorkflowStub(
            $this->serviceClient,
            new ClientOptions(),
            \JMac\Testing\Double::for(DataConverterInterface::class),
            (new PipelineProvider([]))->getPipeline(WorkflowClientCallsInterceptor::class),
        );
        $this->workflowStub->setExecution(new WorkflowExecution());
    }

    #[\Testo\Test]
    public function testSignalThrowsWorkflowNotFoundException(): void
    {
        $status = new \stdClass();
        $status->details = 'status details';
        $status->code = StatusCode::NOT_FOUND;
        $serviceClientException = new ServiceClientException($status);
        $this->serviceClient->expects('SignalWorkflowExecution')->times(1)->throws($serviceClientException);

        \Testo\Expect::exception(WorkflowNotFoundException::class);

        $this->workflowStub->signal('signalName');
    }

    #[\Testo\Test]
    public function testSignalThrowsWorkflowServiceException(): void
    {
        $status = new \stdClass();
        $status->details = 'status details';
        $status->code = StatusCode::INTERNAL;
        $serviceClientException = new ServiceClientException($status);
        $this->serviceClient->expects('SignalWorkflowExecution')->times(1)->throws($serviceClientException);

        \Testo\Expect::exception(WorkflowServiceException::class);

        $this->workflowStub->signal('signalName');
    }

    #[\Testo\Test]
    public function testEmptyHistoryContinuesWaitingForHistoryEvents(): void
    {
        $responseWithHistory = (new GetWorkflowExecutionHistoryResponse())
            ->setHistory(
                (new History)->setEvents(
                    [
                        (new HistoryEvent())
                            ->setEventType(EventType::EVENT_TYPE_WORKFLOW_EXECUTION_COMPLETED)
                            ->setWorkflowExecutionCompletedEventAttributes(
                                (new WorkflowExecutionCompletedEventAttributes())->setResult(
                                    (new Payloads())->setPayloads([(new Payload())->setData('hello')])
                                )
                            )
                    ]
                )
            );

        $this->serviceClient->expects('GetWorkflowExecutionHistory')->times(2)->returns(new GetWorkflowExecutionHistoryResponse(), $responseWithHistory);

        $result = $this->workflowStub->getResult();
        \Testo\Assert::null($result);
    }

    #[\Testo\Test]
    public function testCloseEventReceivedAtDeadlineIsReturned(): void
    {
        $this->serviceClient->expects('GetWorkflowExecutionHistory')->times(1)->returns(self::completedResponse());

        \Testo\Assert::null($this->workflowStub->getResult(timeout: 0));
    }

    #[\Testo\Test]
    public function testEmptyHistoryAtDeadlineThrowsTimeoutException(): void
    {
        $this->serviceClient->expects('GetWorkflowExecutionHistory')->times(1)->returns(new GetWorkflowExecutionHistoryResponse());

        \Testo\Expect::exception(TimeoutException::class);

        $this->workflowStub->getResult(timeout: 0);
    }

    #[\Testo\Test]
    public function testEmptyHistoryAfterThePositiveTimeoutThrowsTimeoutException(): void
    {
        $this->serviceClient->allows('getContext')->returns(Context::default());

        $this->serviceClient->expects('GetWorkflowExecutionHistory')->times(1)->resolves(static function (mixed $request, ContextInterface $context): GetWorkflowExecutionHistoryResponse {
            \time_sleep_until((float) $context->getDeadline()->format('U.u') + 0.001);
            return new GetWorkflowExecutionHistoryResponse();
        });

        \Testo\Expect::exception(TimeoutException::class);

        $this->workflowStub->getResult(timeout: 1);
    }

    #[\Testo\Test]
    public function testContinueAsNewKeepsTheDeadlineOfTheFirstPoll(): void
    {
        $this->serviceClient->allows('getContext')->returns(Context::default());

        $continuedAsNew = (new GetWorkflowExecutionHistoryResponse())
            ->setHistory(
                (new History())->setEvents([
                    (new HistoryEvent())
                        ->setEventType(EventType::EVENT_TYPE_WORKFLOW_EXECUTION_CONTINUED_AS_NEW)
                        ->setWorkflowExecutionContinuedAsNewEventAttributes(
                            (new WorkflowExecutionContinuedAsNewEventAttributes())->setNewExecutionRunId('next-run'),
                        ),
                ]),
            );
        $deadlines = [];
        $this->serviceClient->expects('GetWorkflowExecutionHistory')->times(2)->with(\JMac\Testing\Matching\Argument::any(), \JMac\Testing\Matching\Argument::satisfies(static function (ContextInterface $context) use (&$deadlines): bool {
            $deadlines[] = $context->getDeadline()->format('U.u');
            return true;
        }), \JMac\Testing\Matching\Argument::remaining())->returns($continuedAsNew, self::completedResponse());

        $this->workflowStub->getResult(timeout: 60);

        \Testo\Assert::count($deadlines, 2);
        \Testo\Assert::same($deadlines[1], $deadlines[0]);
        \Testo\Assert::numeric((float) $deadlines[0])->greaterThanOrEqual(\microtime(true) + 55)->lessThanOrEqual(\microtime(true) + 65);
    }

    #[\Testo\Test]
    public function testTimeoutKeepsTheContextOfTheClient(): void
    {
        $retryOptions = RpcRetryOptions::new();
        $this->serviceClient->allows('getContext')->returns(Context::default()->withMetadata(['x-client' => ['value']])->withRetryOptions($retryOptions));

        $this->serviceClient->expects('GetWorkflowExecutionHistory')->times(1)->with(\JMac\Testing\Matching\Argument::any(), \JMac\Testing\Matching\Argument::satisfies(static fn(ContextInterface $context): bool => $context->getMetadata() === ['x-client' => ['value']]
            && $context->getRetryOptions() === $retryOptions), \JMac\Testing\Matching\Argument::remaining())->returns(self::completedResponse());

        $this->workflowStub->getResult(timeout: 60);
    }

    private static function completedResponse(): GetWorkflowExecutionHistoryResponse
    {
        return (new GetWorkflowExecutionHistoryResponse())
            ->setHistory(
                (new History())->setEvents([
                    (new HistoryEvent())
                        ->setEventType(EventType::EVENT_TYPE_WORKFLOW_EXECUTION_COMPLETED)
                        ->setWorkflowExecutionCompletedEventAttributes(new WorkflowExecutionCompletedEventAttributes()),
                ]),
            );
    }
}
