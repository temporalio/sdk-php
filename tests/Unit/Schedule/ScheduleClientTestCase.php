<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Schedule;

use Spiral\Attributes\AttributeReader;
use Temporal\Api\Workflowservice\V1\CreateScheduleRequest;
use Temporal\Api\Workflowservice\V1\CreateScheduleResponse;
use Temporal\Api\Workflowservice\V1\ListSchedulesRequest;
use Temporal\Api\Workflowservice\V1\ListSchedulesResponse;
use Temporal\Client\ClientOptions;
use Temporal\Client\GRPC\ServiceClientInterface;
use Temporal\Client\Schedule\Action\StartWorkflowAction;
use Temporal\Client\Schedule\BackfillPeriod;
use Temporal\Client\Schedule\Policy\ScheduleOverlapPolicy;
use Temporal\Client\Schedule\Policy\SchedulePolicies;
use Temporal\Client\Schedule\Schedule;
use Temporal\Client\Schedule\ScheduleOptions;
use Temporal\Client\Schedule\Spec\CalendarSpec;
use Temporal\Client\Schedule\Spec\Range;
use Temporal\Client\Schedule\Spec\ScheduleSpec;
use Temporal\Client\Schedule\Spec\ScheduleState;
use Temporal\Client\Schedule\Spec\StructuredCalendarSpec;
use Temporal\Client\ScheduleClient;
use Temporal\Common\IdReusePolicy as WorkflowIdReusePolicy;
use Temporal\Common\RetryOptions;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\DataConverterInterface;
use Temporal\Internal\Marshaller\Mapper\AttributeMapperFactory;
use Temporal\Internal\Marshaller\Marshaller;
use Temporal\Internal\Marshaller\ProtoToArrayConverter;
use Temporal\Tests\TestCase;

#[\Testo\Codecov\Covers(\Temporal\Client\ScheduleClient::class)]
class ScheduleClientTestCase extends TestCase
{
    #[\Testo\Test]
    public function testCreateSchedule(): void
    {
        $testContext = new class {
            public CreateScheduleRequest $request;
        };
        // Prepare mocks
        $clientMock = \JMac\Testing\Double::for(ServiceClientInterface::class);
        $clientMock->expects('withContext')->times(1)->returns($clientMock);
        $clientMock->expects('CreateSchedule')->times(1)->with(\JMac\Testing\Matching\Argument::satisfies(static fn(CreateScheduleRequest $request) => $testContext->request = $request or true), \JMac\Testing\Matching\Argument::remaining())->returns((new CreateScheduleResponse())->setConflictToken('test-conflict-token'));
        $scheduleClient = $this->createScheduleClient(
            client: $clientMock,
        );
        $scheduleDto = $this->getScheduleDto();

        $result = $scheduleClient->createSchedule($scheduleDto, scheduleId: 'test-id');

        \Testo\Assert::true(isset($testContext->request));
        \Testo\Assert::same($testContext->request->getNamespace(), 'default');
        \Testo\Assert::same($testContext->request->getScheduleId(), 'test-id');
        \Testo\Assert::same($result->getID(), 'test-id');
        \Testo\Assert::same($testContext->request->getSchedule()->getAction()->getStartWorkflow()->getWorkflowId(), 'workflow-id');
    }

    #[\Testo\Test]
    public function testCreateScheduleBackfillKeepsSubSecondTime(): void
    {
        $testContext = new class {
            public CreateScheduleRequest $request;
        };
        $clientMock = \JMac\Testing\Double::for(ServiceClientInterface::class);
        $clientMock->allows('withContext')->returns($clientMock);
        $clientMock->expects('CreateSchedule')->times(1)->with(\JMac\Testing\Matching\Argument::satisfies(static fn(CreateScheduleRequest $request) => $testContext->request = $request or true), \JMac\Testing\Matching\Argument::remaining())->returns(new CreateScheduleResponse());
        $scheduleClient = $this->createScheduleClient(
            client: $clientMock,
        );

        $scheduleClient->createSchedule(
            $this->getScheduleDto(),
            ScheduleOptions::new()->withBackfills(BackfillPeriod::new('@1700000000.005', '@1700000060.5')),
            'test-id',
        );

        $backfill = $testContext->request->getInitialPatch()->getBackfillRequest()[0];
        \Testo\Assert::same([$backfill->getStartTime()->getSeconds(), $backfill->getStartTime()->getNanos()], [1700000000, 5_000_000]);
        \Testo\Assert::same([$backfill->getEndTime()->getSeconds(), $backfill->getEndTime()->getNanos()], [1700000060, 500_000_000]);
    }

    #[\Testo\Test]
    public function testCreateScheduleNamespaceFromOptions(): void
    {
        $testContext = new class {
            public CreateScheduleRequest $request;
        };
        // Prepare mocks
        $clientMock = \JMac\Testing\Double::for(ServiceClientInterface::class);
        $clientMock->expects('withContext')->times(1)->returns($clientMock);
        $clientMock->expects('CreateSchedule')->times(1)->with(\JMac\Testing\Matching\Argument::satisfies(static fn(CreateScheduleRequest $request) => $testContext->request = $request or true), \JMac\Testing\Matching\Argument::remaining())->returns((new CreateScheduleResponse())->setConflictToken('test-conflict-token'));
        $scheduleClient = $this->createScheduleClient(
            client: $clientMock,
        );
        $scheduleDto = $this->getScheduleDto();

        $scheduleClient->createSchedule(
            $scheduleDto,
            options: ScheduleOptions::new()->withNamespace('test-namespace'),
            scheduleId: 'test-id',
        );

        \Testo\Assert::true(isset($testContext->request));
        \Testo\Assert::same($testContext->request->getNamespace(), 'test-namespace');
    }

    #[\Testo\Test]
    public function testCreateScheduleNamespaceFromServiceClient(): void
    {
        $testContext = new class {
            public CreateScheduleRequest $request;
        };
        // Prepare mocks
        $clientMock = \JMac\Testing\Double::for(ServiceClientInterface::class);
        $clientMock->expects('withContext')->times(1)->returns($clientMock);
        $clientMock->expects('CreateSchedule')->times(1)->with(\JMac\Testing\Matching\Argument::satisfies(static fn(CreateScheduleRequest $request) => $testContext->request = $request or true), \JMac\Testing\Matching\Argument::remaining())->returns((new CreateScheduleResponse())->setConflictToken('test-conflict-token'));
        $scheduleClient = $this->createScheduleClient(
            client: $clientMock,
            clientOptions: (new ClientOptions())->withNamespace('test-namespace'),
        );
        $scheduleDto = $this->getScheduleDto();

        $scheduleClient->createSchedule(
            $scheduleDto,
            options: ScheduleOptions::new(),
            scheduleId: 'test-id',
        );

        \Testo\Assert::true(isset($testContext->request));
        \Testo\Assert::same($testContext->request->getNamespace(), 'test-namespace');
    }

    #[\Testo\Test]
    public function testCreateScheduleWithoutWorkflowId(): void
    {
        $testContext = new class {
            public CreateScheduleRequest $request;
        };
        // Prepare mocks
        $clientMock = \JMac\Testing\Double::for(ServiceClientInterface::class);
        $clientMock->expects('withContext')->times(1)->returns($clientMock);
        $clientMock->expects('CreateSchedule')->times(1)->with(\JMac\Testing\Matching\Argument::satisfies(static fn(CreateScheduleRequest $request) => $testContext->request = $request or true), \JMac\Testing\Matching\Argument::remaining())->returns((new CreateScheduleResponse())->setConflictToken('test-conflict-token'));
        $scheduleClient = $this->createScheduleClient(
            client: $clientMock,
        );
        $result = $scheduleClient->createSchedule(
            Schedule::new()->withAction(
                StartWorkflowAction::new('PingSite'),
            ),
            scheduleId: 'test-id',
        );

        \Testo\Assert::true(isset($testContext->request));
        \Testo\Assert::false(empty($testContext->request->getSchedule()->getAction()->getStartWorkflow()->getWorkflowId()));
    }

    #[\Testo\Test]
    public function testListSchedules(): void
    {
        $testContext = new class {
            public ListSchedulesRequest $request;
        };
        // Prepare mocks
        $clientMock = \JMac\Testing\Double::for(ServiceClientInterface::class);
        $clientMock->expects('withContext')->times(1)->returns($clientMock);
        $clientMock->expects('ListSchedules')->times(1)->with(\JMac\Testing\Matching\Argument::satisfies(static fn(ListSchedulesRequest $request) => $testContext->request = $request or true), \JMac\Testing\Matching\Argument::remaining())->returns((new ListSchedulesResponse()));
        $scheduleClient = $this->createScheduleClient(
            client: $clientMock,
        );

        $scheduleClient->listSchedules('default-namespace', 150);

        \Testo\Assert::true(isset($testContext->request));
        \Testo\Assert::same($testContext->request->getNamespace(), 'default-namespace');
        \Testo\Assert::same($testContext->request->getMaximumPageSize(), 150);
    }

    #[\Testo\Test]
    public function testScheduleMarshalling(): void
    {
        $converter = DataConverter::createDefault();
        $protoConverter = new ProtoToArrayConverter($converter);
        $marshaller = new Marshaller(
            new AttributeMapperFactory(new AttributeReader()),
        );
        $testContext = new class {
            public CreateScheduleRequest $request;
        };
        // Prepare mocks
        $clientMock = \JMac\Testing\Double::for(ServiceClientInterface::class);
        $clientMock->expects('withContext')->times(1)->returns($clientMock);
        $clientMock->expects('CreateSchedule')->times(1)->with(\JMac\Testing\Matching\Argument::satisfies(static fn(CreateScheduleRequest $request) => $testContext->request = $request or true), \JMac\Testing\Matching\Argument::remaining())->returns((new CreateScheduleResponse())->setConflictToken('test-conflict-token'));
        $scheduleClient = $this->createScheduleClient(
            client: $clientMock,
            converter: $converter,
        );
        $initScheduleDto = $this->getScheduleDto();

        $scheduleClient->createSchedule($initScheduleDto);
        \Testo\Assert::true(isset($testContext->request));
        $protoSchedule = $testContext->request->getSchedule();

        $rehydrated = (new \ReflectionClass(Schedule::class))->newInstanceWithoutConstructor();
        $values = $protoConverter->convert($protoSchedule);

        $rehydrated = $marshaller->unmarshal($values, $rehydrated);

        // Compare Specs
        \Testo\Assert::equals($rehydrated->spec->timezoneName, $initScheduleDto->spec->timezoneName);
        \Testo\Assert::equals($rehydrated->spec->startTime, $initScheduleDto->spec->startTime);
        \Testo\Assert::equals($rehydrated->spec->endTime, $initScheduleDto->spec->endTime);
        $this->assertEqualIntervals($initScheduleDto->spec->jitter, $rehydrated->spec->jitter);
        \Testo\Assert::equals($rehydrated->spec->calendarList, $initScheduleDto->spec->calendarList);
        \Testo\Assert::equals($rehydrated->spec->cronStringList, $initScheduleDto->spec->cronStringList);
        \Testo\Assert::equals($rehydrated->spec->structuredCalendarList, $initScheduleDto->spec->structuredCalendarList);
        \Testo\Assert::equals($rehydrated->spec->excludeCalendarList, $initScheduleDto->spec->excludeCalendarList);
        \Testo\Assert::equals($rehydrated->spec->intervalList, $initScheduleDto->spec->intervalList);
        \Testo\Assert::equals($rehydrated->spec->timezoneData, $initScheduleDto->spec->timezoneData);
        \Testo\Assert::equals($rehydrated->spec->excludeStructuredCalendarList, $initScheduleDto->spec->excludeStructuredCalendarList);


        \Testo\Assert::equals($rehydrated->state, $initScheduleDto->state);
        \Testo\Assert::equals($rehydrated->policies->overlapPolicy, $initScheduleDto->policies->overlapPolicy);
        $this->assertEqualIntervals($initScheduleDto->policies->catchupWindow, $rehydrated->policies->catchupWindow);
        \Testo\Assert::equals($rehydrated->policies->pauseOnFailure, $initScheduleDto->policies->pauseOnFailure);
        // Compare each Action property individually
        $action0 = $initScheduleDto->action;
        $action1 = $rehydrated->action;
        \Testo\Assert::same($action1->workflowId, $action0->workflowId);
        \Testo\Assert::equals($action1->workflowType, $action0->workflowType);
        \Testo\Assert::equals($action1->taskQueue, $action0->taskQueue);
        \Testo\Assert::same($action1->input->getValues(), $action0->input->getValues());
        $this->assertEqualIntervals($action0->workflowExecutionTimeout, $action1->workflowExecutionTimeout);
        $this->assertEqualIntervals($action0->workflowRunTimeout, $action1->workflowRunTimeout);
        $this->assertEqualIntervals($action0->workflowTaskTimeout, $action1->workflowTaskTimeout);
        \Testo\Assert::same($action1->workflowIdReusePolicy, $action0->workflowIdReusePolicy);
        \Testo\Assert::same($action1->retryPolicy->initialInterval, $action0->retryPolicy->initialInterval);
        \Testo\Assert::same($action1->retryPolicy->backoffCoefficient, $action0->retryPolicy->backoffCoefficient);
        \Testo\Assert::same($action1->retryPolicy->maximumInterval, $action0->retryPolicy->maximumInterval);
        \Testo\Assert::same($action1->retryPolicy->maximumAttempts, $action0->retryPolicy->maximumAttempts);
        \Testo\Assert::same($action1->retryPolicy->nonRetryableExceptions, $action0->retryPolicy->nonRetryableExceptions);
        \Testo\Assert::same($action1->memo->getValues(), $action0->memo->getValues());
        \Testo\Assert::same($action1->searchAttributes->getValues(), $action0->searchAttributes->getValues());
        \Testo\Assert::same($action1->header->getValues(), $action0->header->getValues());
    }

    #[\Testo\Test]
    public function testGetHandle(): void
    {
        $scheduleClient = $this->createScheduleClient();

        $result = $scheduleClient->getHandle('test-id', 'test-namespace');

        \Testo\Assert::same($result->getID(), 'test-id');
    }

    /**
     * Create a ScheduleClient with mocked dependencies
     */
    private function createScheduleClient(
        ?ServiceClientInterface $client = null,
        ?ClientOptions $clientOptions = null,
        ?DataConverterInterface $converter = null,
    ): ScheduleClient {
        if ($clientOptions === null) {
            $clientOptions = \JMac\Testing\Double::for(ClientOptions::class);
            $clientOptions->identity = 'test-identity';
        }
        return ScheduleClient::create(
            $client ?? \JMac\Testing\Double::for(ServiceClientInterface::class),
            $clientOptions,
            $converter ?? DataConverter::createDefault(),
        );
    }

    /**
     * Prepare a rich Schedule DTO
     */
    private function getScheduleDto(): Schedule
    {
        return Schedule::new()->withAction(
            StartWorkflowAction::new('PingSite')
                ->withInput(['google.com'])
                ->withTaskQueue('default')
                ->withRetryPolicy(RetryOptions::new()->withMaximumAttempts(3))
                ->withHeader(['foo' => 'bar'])
                ->withWorkflowExecutionTimeout('40m')
                ->withWorkflowRunTimeout('30m')
                ->withWorkflowTaskTimeout('10m')
                ->withMemo(['foo' => 'memo'])
                ->withSearchAttributes(['foo' => 'search'])
                ->withWorkflowId('workflow-id')
                ->withWorkflowIdReusePolicy(WorkflowIdReusePolicy::AllowDuplicateFailedOnly),
        )->withSpec(
            ScheduleSpec::new()
                ->withStructuredCalendarList(
                    StructuredCalendarSpec::new()
                        ->withDaysOfWeek(Range::new(1, 5))
                        ->withHours(Range::new(9, 9), Range::new(12, 12)),
                )
                ->withCalendarList(
                    CalendarSpec::new()
                        ->withSecond(6)
                        ->withMinute('*/6')
                        ->withComment('test comment'),
                )
                ->withCronStringList('0 12 * * 5', '0 12 * * 1')
                ->withStartTime(new \DateTimeImmutable('2024-10-01T00:00:00Z'))
                ->withEndTime(new \DateTimeImmutable('2024-10-31T00:00:00Z'))
                ->withJitter('10m')
                ->withTimezoneName('UTC'),
        )->withPolicies(
            SchedulePolicies::new()
                ->withCatchupWindow('10m')
                ->withPauseOnFailure(true)
                ->withOverlapPolicy(ScheduleOverlapPolicy::CancelOther),
        )->withState(
            ScheduleState::new()
                ->withLimitedActions(true)
                ->withRemainingActions(10)
                ->withPaused(true)
                ->withNotes('test notes'),
        );
    }
}
