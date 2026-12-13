<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Schedule;

use Google\Protobuf\Duration;
use Spiral\Attributes\AttributeReader;
use Temporal\Api\Schedule\V1\BackfillRequest;
use Temporal\Api\Schedule\V1\IntervalSpec as IntervalSpecMessage;
use Temporal\Api\Schedule\V1\Range;
use Temporal\Api\Schedule\V1\Schedule as ScheduleMessage;
use Temporal\Api\Schedule\V1\SchedulePolicies as SchedulePoliciesMessage;
use Temporal\Api\Schedule\V1\ScheduleSpec as ScheduleSpecMessage;
use Temporal\Api\Schedule\V1\ScheduleState as ScheduleStateMessage;
use Temporal\Api\Schedule\V1\StructuredCalendarSpec as StructuredCalendarSpecMessage;
use Temporal\Api\Workflowservice\V1\DeleteScheduleRequest;
use Temporal\Api\Workflowservice\V1\DeleteScheduleResponse;
use Temporal\Api\Workflowservice\V1\DescribeScheduleRequest;
use Temporal\Api\Workflowservice\V1\DescribeScheduleResponse;
use Temporal\Api\Workflowservice\V1\ListScheduleMatchingTimesRequest as ListSchedulesRequest;
use Temporal\Api\Workflowservice\V1\ListScheduleMatchingTimesResponse;
use Temporal\Api\Workflowservice\V1\PatchScheduleRequest;
use Temporal\Api\Workflowservice\V1\PatchScheduleResponse;
use Temporal\Api\Workflowservice\V1\UpdateScheduleRequest;
use Temporal\Api\Workflowservice\V1\UpdateScheduleResponse;
use Temporal\Client\ClientOptions;
use Temporal\Client\GRPC\ServiceClientInterface;
use Temporal\Client\Schedule\BackfillPeriod;
use Temporal\Client\Schedule\Policy\ScheduleOverlapPolicy;
use Temporal\Client\Schedule\Schedule;
use Temporal\Client\Schedule\ScheduleHandle;
use Temporal\Client\Schedule\Update\ScheduleUpdate;
use Temporal\Client\Schedule\Update\ScheduleUpdateInput;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\DataConverterInterface;
use Temporal\DataConverter\EncodedCollection;
use Temporal\Exception\InvalidArgumentException;
use Temporal\Internal\Marshaller\Mapper\AttributeMapperFactory;
use Temporal\Internal\Marshaller\Marshaller;
use Temporal\Internal\Marshaller\MarshallerInterface;
use Temporal\Internal\Marshaller\ProtoToArrayConverter;

#[\Testo\Codecov\Covers(\Temporal\Client\Schedule\ScheduleHandle::class)]
class ScheduleHandleTestCase
{
    #[\Testo\Test]
    public function testGetId(): void
    {
        $scheduleHandle = $this->createScheduleHandle(id: 'test-id-test');

        \Testo\Assert::same($scheduleHandle->getId(), 'test-id-test');
    }

    /**
     * Test that the delete method calls the correct GRPC method with the correct arguments.
     */
    #[\Testo\Test]
    public function testDelete(): void
    {
        $testContext = new class {
            public DeleteScheduleRequest $request;
        };
        // Prepare mocks
        $clientMock = \JMac\Testing\Double::for(ServiceClientInterface::class);
        $clientMock->expects('DeleteSchedule')->times(1)->with(\JMac\Testing\Matching\Argument::satisfies(fn (DeleteScheduleRequest $request) => $testContext->request = $request or true), \JMac\Testing\Matching\Argument::remaining())->returns(new DeleteScheduleResponse());

        $scheduleHandle = $this->createScheduleHandle(
            client: $clientMock,
        );

        $scheduleHandle->delete();

        \Testo\Assert::true(isset($testContext->request));
        \Testo\Assert::same($testContext->request->getNamespace(), 'default');
        \Testo\Assert::same($testContext->request->getScheduleId(), 'test-id');
        \Testo\Assert::same($testContext->request->getIdentity(), 'test-identity');
    }

    #[\Testo\Test]
    public function testTrigger(): void
    {
        $testContext = new class {
            public PatchScheduleRequest $request;
        };
        // Prepare mocks
        $clientMock = \JMac\Testing\Double::for(ServiceClientInterface::class);
        $clientMock->expects('PatchSchedule')->times(1)->with(\JMac\Testing\Matching\Argument::satisfies(fn (PatchScheduleRequest $request) => $testContext->request = $request or true), \JMac\Testing\Matching\Argument::remaining())->returns(new PatchScheduleResponse());

        $scheduleHandle = $this->createScheduleHandle(
            client: $clientMock,
        );

        $scheduleHandle->trigger(ScheduleOverlapPolicy::AllowAll);

        \Testo\Assert::true(isset($testContext->request));
        \Testo\Assert::same($testContext->request->getNamespace(), 'default');
        \Testo\Assert::same($testContext->request->getScheduleId(), 'test-id');
        $triggerImmediately = $testContext->request->getPatch()->getTriggerImmediately();
        \Testo\Assert::notNull($triggerImmediately);
        \Testo\Assert::same($triggerImmediately->getOverlapPolicy(), ScheduleOverlapPolicy::AllowAll->value);
    }

    #[\Testo\Test]
    public function testPause(): void
    {
        $testContext = new class {
            public PatchScheduleRequest $request;
        };
        // Prepare mocks
        $clientMock = \JMac\Testing\Double::for(ServiceClientInterface::class);
        $clientMock->expects('PatchSchedule')->times(1)->with(\JMac\Testing\Matching\Argument::satisfies(fn (PatchScheduleRequest $request) => $testContext->request = $request or true), \JMac\Testing\Matching\Argument::remaining())->returns(new PatchScheduleResponse());

        $scheduleHandle = $this->createScheduleHandle(
            client: $clientMock,
        );

        $scheduleHandle->pause();

        \Testo\Assert::true(isset($testContext->request));
        \Testo\Assert::same($testContext->request->getNamespace(), 'default');
        \Testo\Assert::same($testContext->request->getScheduleId(), 'test-id');
        \Testo\Assert::same($testContext->request->getPatch()->getPause(), 'Paused via PHP SDK');
    }

    #[\Testo\Test]
    public function testPauseWithWrongArgument(): void
    {
        $scheduleHandle = $this->createScheduleHandle();

        \Testo\Expect::exception(InvalidArgumentException::class);

        $scheduleHandle->pause('');
    }

    #[\Testo\Test]
    public function testUnpause(): void
    {
        $testContext = new class {
            public PatchScheduleRequest $request;
        };
        // Prepare mocks
        $clientMock = \JMac\Testing\Double::for(ServiceClientInterface::class);
        $clientMock->expects('PatchSchedule')->times(1)->with(\JMac\Testing\Matching\Argument::satisfies(fn (PatchScheduleRequest $request) => $testContext->request = $request or true), \JMac\Testing\Matching\Argument::remaining())->returns(new PatchScheduleResponse());

        $scheduleHandle = $this->createScheduleHandle(
            client: $clientMock,
        );

        $scheduleHandle->unpause();

        \Testo\Assert::true(isset($testContext->request));
        \Testo\Assert::same($testContext->request->getNamespace(), 'default');
        \Testo\Assert::same($testContext->request->getScheduleId(), 'test-id');
        \Testo\Assert::same($testContext->request->getPatch()->getUnpause(), 'Unpaused via PHP SDK');
    }

    #[\Testo\Test]
    public function testUnpauseWithWrongArgument(): void
    {
        $scheduleHandle = $this->createScheduleHandle();

        \Testo\Expect::exception(InvalidArgumentException::class);

        $scheduleHandle->unpause('');
    }

    /**
     * Test that the backfill method calls the correct GRPC method with the correct arguments.
     */
    #[\Testo\Test]
    public function testBackfill(): void
    {
        $testContext = new class {
            public PatchScheduleRequest $request;
        };
        // Prepare mocks
        $clientMock = \JMac\Testing\Double::for(ServiceClientInterface::class);
        $clientMock->expects('PatchSchedule')->times(1)->with(\JMac\Testing\Matching\Argument::satisfies(fn (PatchScheduleRequest $request) => $testContext->request = $request or true), \JMac\Testing\Matching\Argument::remaining())->returns(new PatchScheduleResponse());
        $scheduleHandle = $this->createScheduleHandle(
            client: $clientMock,
        );

        $scheduleHandle->backfill([
            BackfillPeriod::new('2021-01-01', '2021-01-02', ScheduleOverlapPolicy::CancelOther),
            BackfillPeriod::new('2021-01-03', '2021-01-04', ScheduleOverlapPolicy::BufferAll),
        ]);

        \Testo\Assert::true(isset($testContext->request));
        \Testo\Assert::same($testContext->request->getNamespace(), 'default');
        \Testo\Assert::same($testContext->request->getScheduleId(), 'test-id');
        // Test BackfillRequest
        $backfills = $testContext->request->getPatch()->getBackfillRequest();
        \Testo\Assert::count($backfills, 2);
        $backfill0 = $backfills[0];
        $backfill1 = $backfills[1];
        \Testo\Assert::instanceOf($backfill0, BackfillRequest::class);
        \Testo\Assert::instanceOf($backfill1, BackfillRequest::class);
        \Testo\Assert::same($backfill0->getStartTime()->toDateTime()->format('Y-m-d'), '2021-01-01');
        \Testo\Assert::same($backfill0->getEndTime()->toDateTime()->format('Y-m-d'), '2021-01-02');
        \Testo\Assert::same($backfill0->getOverlapPolicy(), ScheduleOverlapPolicy::CancelOther->value);
        \Testo\Assert::same($backfill1->getStartTime()->toDateTime()->format('Y-m-d'), '2021-01-03');
        \Testo\Assert::same($backfill1->getEndTime()->toDateTime()->format('Y-m-d'), '2021-01-04');
        \Testo\Assert::same($backfill1->getOverlapPolicy(), ScheduleOverlapPolicy::BufferAll->value);
    }

    #[\Testo\Test]
    public function testUpdate(): void
    {
        $testContext = new class {
            public UpdateScheduleRequest $request;
        };
        // Prepare mocks
        $clientMock = \JMac\Testing\Double::for(ServiceClientInterface::class);
        $clientMock->expects('UpdateSchedule')->times(1)->with(\JMac\Testing\Matching\Argument::satisfies(fn (UpdateScheduleRequest $request) => $testContext->request = $request or true), \JMac\Testing\Matching\Argument::remaining())->returns(new UpdateScheduleResponse());
        $scheduleHandle = $this->createScheduleHandle(client: $clientMock);

        $scheduleHandle->update(Schedule::new(), 'test-conflict-token');

        \Testo\Assert::true(isset($testContext->request));
        \Testo\Assert::same($testContext->request->getNamespace(), 'default');
        \Testo\Assert::same($testContext->request->getScheduleId(), 'test-id');
        \Testo\Assert::same($testContext->request->getIdentity(), 'test-identity');
        \Testo\Assert::same($testContext->request->getConflictToken(), 'test-conflict-token');
        \Testo\Assert::notNull($testContext->request->getRequestId());
        \Testo\Assert::notNull($testContext->request->getSchedule());
    }

    #[\Testo\Test]
    public function testUpdateUsingClosureDefaults(): void
    {
        $testContext = new class {
            public UpdateScheduleRequest $request;
        };
        // Prepare mocks
        $clientMock = \JMac\Testing\Double::for(ServiceClientInterface::class);
        $clientMock->expects('DescribeSchedule')->times(1)->returns((new DescribeScheduleResponse()));
        $clientMock->expects('UpdateSchedule')->times(1)->with(\JMac\Testing\Matching\Argument::satisfies(fn (UpdateScheduleRequest $request) => $testContext->request = $request or true), \JMac\Testing\Matching\Argument::remaining())->returns(new UpdateScheduleResponse());
        $scheduleHandle = $this->createScheduleHandle(client: $clientMock);

        $scheduleHandle->update(function (ScheduleUpdateInput $input): ScheduleUpdate {
            $schedule = Schedule::new();
            $sa = EncodedCollection::fromValues(['foo' => 'bar']);
            return ScheduleUpdate::new($schedule)
                ->withSearchAttributes($sa);
        }, 'test-conflict-token');

        \Testo\Assert::true(isset($testContext->request));
        \Testo\Assert::same($testContext->request->getNamespace(), 'default');
        \Testo\Assert::same($testContext->request->getScheduleId(), 'test-id');
        \Testo\Assert::same($testContext->request->getIdentity(), 'test-identity');
        \Testo\Assert::same($testContext->request->getConflictToken(), 'test-conflict-token');
        \Testo\Assert::notNull($testContext->request->getRequestId());
        \Testo\Assert::notNull($testContext->request->getSchedule());
        // Search attributes
        $sa = EncodedCollection::fromPayloadCollection(
            $testContext->request->getSearchAttributes()->getIndexedFields(),
            DataConverter::createDefault(),
        )->getValues();
        \Testo\Assert::same($sa, ['foo' => 'bar']);
    }

    #[\Testo\Test]
    public function testUpdateKeepsDurationsOfDescribedSchedule(): void
    {
        $testContext = new class {
            public UpdateScheduleRequest $request;
        };
        $clientMock = \JMac\Testing\Double::for(ServiceClientInterface::class);
        $clientMock->expects('DescribeSchedule')->times(1)->returns((new DescribeScheduleResponse())->setSchedule(
            (new ScheduleMessage())
                ->setSpec((new ScheduleSpecMessage())->setInterval([
                    (new IntervalSpecMessage())->setInterval((new Duration())->setSeconds(40 * 86400)),
                ]))
                ->setPolicies((new SchedulePoliciesMessage())->setCatchupWindow(
                    (new Duration())->setSeconds(365 * 86400),
                ))
                ->setState(new ScheduleStateMessage()),
        ));
        $clientMock->expects('UpdateSchedule')->times(1)->with(\JMac\Testing\Matching\Argument::satisfies(fn (UpdateScheduleRequest $request) => $testContext->request = $request or true), \JMac\Testing\Matching\Argument::remaining())->returns(new UpdateScheduleResponse());
        $scheduleHandle = $this->createScheduleHandle(client: $clientMock);

        $scheduleHandle->update(
            static fn(ScheduleUpdateInput $input): ScheduleUpdate => ScheduleUpdate::new($input->description->schedule),
        );

        $schedule = $testContext->request->getSchedule();
        \Testo\Assert::same((int) $schedule->getSpec()->getInterval()[0]->getInterval()->getSeconds(), 40 * 86400);
        \Testo\Assert::same((int) $schedule->getPolicies()->getCatchupWindow()->getSeconds(), 365 * 86400);
    }

    #[\Testo\Test]
    public function testDescribe(): void
    {
        $testContext = new class {
            public DescribeScheduleRequest $request;
        };
        // Prepare mocks
        $clientMock = \JMac\Testing\Double::for(ServiceClientInterface::class);
        $clientMock->expects('DescribeSchedule')->times(1)->with(\JMac\Testing\Matching\Argument::satisfies(fn (DescribeScheduleRequest $request) => $testContext->request = $request or true), \JMac\Testing\Matching\Argument::remaining())->returns((new DescribeScheduleResponse())->setConflictToken('test-conflict-token'));
        $scheduleHandle = $this->createScheduleHandle(
            client: $clientMock,
        );

        $result = $scheduleHandle->describe();

        \Testo\Assert::true(isset($testContext->request));
        \Testo\Assert::same($testContext->request->getNamespace(), 'default');
        \Testo\Assert::same($testContext->request->getScheduleId(), 'test-id');
        // Test result
        \Testo\Assert::same($result->conflictToken, 'test-conflict-token');
    }

    #[\Testo\Test]
    public function testDescribeUnwrapsStructuredCalendar(): void
    {
        $clientMock = \JMac\Testing\Double::for(ServiceClientInterface::class);
        $clientMock->expects('DescribeSchedule')->times(1)->returns((new DescribeScheduleResponse())->setSchedule(
            (new ScheduleMessage())->setSpec(
                (new ScheduleSpecMessage())
                    ->setTimezoneName('Europe/Moscow')
                    ->setStructuredCalendar([
                        (new StructuredCalendarSpecMessage())
                            ->setComment('every minute')
                            ->setSecond([(new Range())->setStart(0)->setEnd(0)->setStep(1)]),
                    ]),
            ),
        ));

        $spec = $this->createScheduleHandle(client: $clientMock)->describe()->schedule->spec;

        \Testo\Assert::same($spec->timezoneName, 'Europe/Moscow');
        \Testo\Assert::count($spec->structuredCalendarList, 1);
        \Testo\Assert::same($spec->structuredCalendarList[0]->comment, 'every minute');
        \Testo\Assert::same($spec->structuredCalendarList[0]->seconds[0]->start, 0);
        \Testo\Assert::same($spec->structuredCalendarList[0]->seconds[0]->step, 1);
    }

    #[\Testo\Test]
    public function testListScheduleMatchingTimes(): void
    {
        $testContext = new class {
            public ListSchedulesRequest $request;
        };
        $resultList = [
            new \DateTimeImmutable('2021-01-01'),
            new \DateTimeImmutable('2021-01-02'),
            new \DateTimeImmutable('2021-01-03'),
            new \DateTimeImmutable('2021-01-04'),
        ];
        // Prepare mocks
        $clientMock = \JMac\Testing\Double::for(ServiceClientInterface::class);
        $clientMock->expects('ListScheduleMatchingTimes')->times(1)->with(\JMac\Testing\Matching\Argument::satisfies(fn (ListSchedulesRequest $request) => $testContext->request = $request or true), \JMac\Testing\Matching\Argument::remaining())->returns((new ListScheduleMatchingTimesResponse())
            ->setStartTime(array_map(static fn(\DateTimeInterface $dateTime) => (new \Google\Protobuf\Timestamp())
                ->setSeconds($dateTime->getTimestamp()), $resultList)));
        $scheduleHandle = $this->createScheduleHandle(
            client: $clientMock,
        );

        $result = $scheduleHandle->listScheduleMatchingTimes(
            new \DateTimeImmutable('2021-01-01'),
            new \DateTimeImmutable('2021-01-04'),
        );

        \Testo\Assert::true(isset($testContext->request));
        \Testo\Assert::same($testContext->request->getNamespace(), 'default');
        \Testo\Assert::same($testContext->request->getScheduleId(), 'test-id');
        // Test ListScheduleMatchingTimesRequest
        \Testo\Assert::same($testContext->request->getStartTime()->toDateTime()->format('Y-m-d'), '2021-01-01');
        \Testo\Assert::same($testContext->request->getEndTime()->toDateTime()->format('Y-m-d'), '2021-01-04');
        // Test result
        \Testo\Assert::instanceOf($result, \Traversable::class);
        \Testo\Assert::instanceOf($result, \Countable::class);
        \Testo\Assert::count($result, 4);
        \Testo\Assert::equals(\iterator_to_array($result), $resultList);
    }

    #[\Testo\Test]
    public function testBackfillKeepsSubSecondTime(): void
    {
        $testContext = new class {
            public PatchScheduleRequest $request;
        };
        $clientMock = \JMac\Testing\Double::for(ServiceClientInterface::class);
        $clientMock->expects('PatchSchedule')->times(1)->with(\JMac\Testing\Matching\Argument::satisfies(fn (PatchScheduleRequest $request) => $testContext->request = $request or true), \JMac\Testing\Matching\Argument::remaining())->returns(new PatchScheduleResponse());
        $scheduleHandle = $this->createScheduleHandle(
            client: $clientMock,
        );

        $scheduleHandle->backfill([
            BackfillPeriod::new('@1700000000.005', '@1700000060.5'),
        ]);

        $backfill = $testContext->request->getPatch()->getBackfillRequest()[0];
        \Testo\Assert::same([$backfill->getStartTime()->getSeconds(), $backfill->getStartTime()->getNanos()], [1700000000, 5_000_000]);
        \Testo\Assert::same([$backfill->getEndTime()->getSeconds(), $backfill->getEndTime()->getNanos()], [1700000060, 500_000_000]);
    }

    #[\Testo\Test]
    public function testListScheduleMatchingTimesKeepsSubSecondTime(): void
    {
        $testContext = new class {
            public ListSchedulesRequest $request;
        };
        $clientMock = \JMac\Testing\Double::for(ServiceClientInterface::class);
        $clientMock->expects('ListScheduleMatchingTimes')->times(1)->with(\JMac\Testing\Matching\Argument::satisfies(fn (ListSchedulesRequest $request) => $testContext->request = $request or true), \JMac\Testing\Matching\Argument::remaining())->returns((new ListScheduleMatchingTimesResponse())->setStartTime([
            (new \Google\Protobuf\Timestamp())->setSeconds(1700000030)->setNanos(300_000_000),
        ]));
        $scheduleHandle = $this->createScheduleHandle(
            client: $clientMock,
        );

        $result = $scheduleHandle->listScheduleMatchingTimes(
            new \DateTimeImmutable('@1700000000.005'),
            new \DateTimeImmutable('@1700000060.5'),
        );

        $request = $testContext->request;
        \Testo\Assert::same([$request->getStartTime()->getSeconds(), $request->getStartTime()->getNanos()], [1700000000, 5_000_000]);
        \Testo\Assert::same([$request->getEndTime()->getSeconds(), $request->getEndTime()->getNanos()], [1700000060, 500_000_000]);
        \Testo\Assert::same(\array_map(
            static fn(\DateTimeImmutable $time): string => $time->format('U.u'),
            \iterator_to_array($result),
        ), ['1700000030.300000']);
    }

    #[\Testo\Test]
    public function testBackfillWithWrongArguments(): void
    {
        $scheduleHandle = $this->createScheduleHandle();

        \Testo\Expect::exception(InvalidArgumentException::class);

        $scheduleHandle->backfill([
            BackfillPeriod::new('2021-01-03', '2021-01-04', ScheduleOverlapPolicy::BufferAll),
            new \stdClass(),
        ]);
    }

    private function createScheduleHandle(
        ?ServiceClientInterface $client = null,
        ?ClientOptions $clientOptions = null,
        ?DataConverterInterface $converter = null,
        ?MarshallerInterface $marshaller = null,
        ?ProtoToArrayConverter $protoConverter = null,
        string $namespace = 'default',
        string $id = 'test-id',
    ): ScheduleHandle {
        if ($clientOptions === null) {
            $clientOptions = \JMac\Testing\Double::for(ClientOptions::class);
            $clientOptions->identity = 'test-identity';
        }
        return new ScheduleHandle(
            $client ?? \JMac\Testing\Double::for(ServiceClientInterface::class),
            $clientOptions,
            $converter = ($converter ?? DataConverter::createDefault()),
            $marshaller ?? new Marshaller(new AttributeMapperFactory(new AttributeReader())),
            $protoConverter ?? new ProtoToArrayConverter($converter),
            $namespace,
            $id,
        );
    }
}
