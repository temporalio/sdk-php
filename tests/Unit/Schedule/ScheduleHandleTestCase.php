<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Schedule;

use PHPUnit\Framework\Attributes\CoversClass;
use Spiral\Attributes\AttributeReader;
use Temporal\Api\Schedule\V1\BackfillRequest;
use Temporal\Api\Schedule\V1\Range;
use Temporal\Api\Schedule\V1\Schedule as ScheduleMessage;
use Temporal\Api\Schedule\V1\ScheduleSpec as ScheduleSpecMessage;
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
use PHPUnit\Framework\TestCase;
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

#[CoversClass(\Temporal\Client\Schedule\ScheduleHandle::class)]
class ScheduleHandleTestCase extends TestCase
{
    public function testGetId(): void
    {
        $scheduleHandle = $this->createScheduleHandle(id: 'test-id-test');

        $this->assertSame('test-id-test', $scheduleHandle->getId());
    }

    /**
     * Test that the delete method calls the correct GRPC method with the correct arguments.
     */
    public function testDelete(): void
    {
        $testContext = new class {
            public DeleteScheduleRequest $request;
        };
        // Prepare mocks
        $clientMock = $this->createMock(ServiceClientInterface::class);
        $clientMock->expects($this->once())
            ->method('DeleteSchedule')
            ->with($this->callback(function (DeleteScheduleRequest $request) use ($testContext): bool {
                $testContext->request = $request;
                return true;
            }))
            ->willReturn(new DeleteScheduleResponse());

        $scheduleHandle = $this->createScheduleHandle(
            client: $clientMock,
        );

        $scheduleHandle->delete();

        $this->assertTrue(isset($testContext->request));
        $this->assertSame('default', $testContext->request->getNamespace());
        $this->assertSame('test-id', $testContext->request->getScheduleId());
        $this->assertSame('test-identity', $testContext->request->getIdentity());
    }

    public function testTrigger(): void
    {
        $testContext = new class {
            public PatchScheduleRequest $request;
        };
        // Prepare mocks
        $clientMock = $this->createMock(ServiceClientInterface::class);
        $clientMock->expects($this->once())
            ->method('PatchSchedule')
            ->with($this->callback(function (PatchScheduleRequest $request) use ($testContext): bool {
                $testContext->request = $request;
                return true;
            }))
            ->willReturn(new PatchScheduleResponse());

        $scheduleHandle = $this->createScheduleHandle(
            client: $clientMock,
        );

        $scheduleHandle->trigger(ScheduleOverlapPolicy::AllowAll);

        $this->assertTrue(isset($testContext->request));
        $this->assertSame('default', $testContext->request->getNamespace());
        $this->assertSame('test-id', $testContext->request->getScheduleId());
        $triggerImmediately = $testContext->request->getPatch()->getTriggerImmediately();
        $this->assertNotNull($triggerImmediately);
        $this->assertSame(ScheduleOverlapPolicy::AllowAll->value, $triggerImmediately->getOverlapPolicy());
    }

    public function testPause(): void
    {
        $testContext = new class {
            public PatchScheduleRequest $request;
        };
        // Prepare mocks
        $clientMock = $this->createMock(ServiceClientInterface::class);
        $clientMock->expects($this->once())
            ->method('PatchSchedule')
            ->with($this->callback(function (PatchScheduleRequest $request) use ($testContext): bool {
                $testContext->request = $request;
                return true;
            }))
            ->willReturn(new PatchScheduleResponse());

        $scheduleHandle = $this->createScheduleHandle(
            client: $clientMock,
        );

        $scheduleHandle->pause();

        $this->assertTrue(isset($testContext->request));
        $this->assertSame('default', $testContext->request->getNamespace());
        $this->assertSame('test-id', $testContext->request->getScheduleId());
        $this->assertSame('Paused via PHP SDK', $testContext->request->getPatch()->getPause());
    }

    public function testPauseWithWrongArgument(): void
    {
        $scheduleHandle = $this->createScheduleHandle();

        $this->expectException(InvalidArgumentException::class);

        $scheduleHandle->pause('');
    }

    public function testUnpause(): void
    {
        $testContext = new class {
            public PatchScheduleRequest $request;
        };
        // Prepare mocks
        $clientMock = $this->createMock(ServiceClientInterface::class);
        $clientMock->expects($this->once())
            ->method('PatchSchedule')
            ->with($this->callback(function (PatchScheduleRequest $request) use ($testContext): bool {
                $testContext->request = $request;
                return true;
            }))
            ->willReturn(new PatchScheduleResponse());

        $scheduleHandle = $this->createScheduleHandle(
            client: $clientMock,
        );

        $scheduleHandle->unpause();

        $this->assertTrue(isset($testContext->request));
        $this->assertSame('default', $testContext->request->getNamespace());
        $this->assertSame('test-id', $testContext->request->getScheduleId());
        $this->assertSame('Unpaused via PHP SDK', $testContext->request->getPatch()->getUnpause());
    }

    public function testUnpauseWithWrongArgument(): void
    {
        $scheduleHandle = $this->createScheduleHandle();

        $this->expectException(InvalidArgumentException::class);

        $scheduleHandle->unpause('');
    }

    /**
     * Test that the backfill method calls the correct GRPC method with the correct arguments.
     */
    public function testBackfill(): void
    {
        $testContext = new class {
            public PatchScheduleRequest $request;
        };
        // Prepare mocks
        $clientMock = $this->createMock(ServiceClientInterface::class);
        $clientMock->expects($this->once())
            ->method('PatchSchedule')
            ->with($this->callback(function (PatchScheduleRequest $request) use ($testContext): bool {
                $testContext->request = $request;
                return true;
            }))
            ->willReturn(new PatchScheduleResponse());
        $scheduleHandle = $this->createScheduleHandle(
            client: $clientMock,
        );

        $scheduleHandle->backfill([
            BackfillPeriod::new('2021-01-01', '2021-01-02', ScheduleOverlapPolicy::CancelOther),
            BackfillPeriod::new('2021-01-03', '2021-01-04', ScheduleOverlapPolicy::BufferAll),
        ]);

        $this->assertTrue(isset($testContext->request));
        $this->assertSame('default', $testContext->request->getNamespace());
        $this->assertSame('test-id', $testContext->request->getScheduleId());
        // Test BackfillRequest
        $backfills = $testContext->request->getPatch()->getBackfillRequest();
        $this->assertCount(2, $backfills);
        $backfill0 = $backfills[0];
        $backfill1 = $backfills[1];
        $this->assertInstanceOf(BackfillRequest::class, $backfill0);
        $this->assertInstanceOf(BackfillRequest::class, $backfill1);
        $this->assertSame('2021-01-01', $backfill0->getStartTime()->toDateTime()->format('Y-m-d'));
        $this->assertSame('2021-01-02', $backfill0->getEndTime()->toDateTime()->format('Y-m-d'));
        $this->assertSame(ScheduleOverlapPolicy::CancelOther->value, $backfill0->getOverlapPolicy());
        $this->assertSame('2021-01-03', $backfill1->getStartTime()->toDateTime()->format('Y-m-d'));
        $this->assertSame('2021-01-04', $backfill1->getEndTime()->toDateTime()->format('Y-m-d'));
        $this->assertSame(ScheduleOverlapPolicy::BufferAll->value, $backfill1->getOverlapPolicy());
    }

    public function testUpdate(): void
    {
        $testContext = new class {
            public UpdateScheduleRequest $request;
        };
        // Prepare mocks
        $clientMock = $this->createMock(ServiceClientInterface::class);
        $clientMock->expects($this->once())
            ->method('UpdateSchedule')
            ->with($this->callback(function (UpdateScheduleRequest $request) use ($testContext): bool {
                $testContext->request = $request;
                return true;
            }))
            ->willReturn(new UpdateScheduleResponse());
        $scheduleHandle = $this->createScheduleHandle(client: $clientMock);

        $scheduleHandle->update(Schedule::new(), 'test-conflict-token');

        $this->assertTrue(isset($testContext->request));
        $this->assertSame('default', $testContext->request->getNamespace());
        $this->assertSame('test-id', $testContext->request->getScheduleId());
        $this->assertSame('test-identity', $testContext->request->getIdentity());
        $this->assertSame('test-conflict-token', $testContext->request->getConflictToken());
        $this->assertNotNull($testContext->request->getRequestId());
        $this->assertNotNull($testContext->request->getSchedule());
    }

    public function testUpdateUsingClosureDefaults(): void
    {
        $testContext = new class {
            public UpdateScheduleRequest $request;
        };
        // Prepare mocks
        $clientMock = $this->createMock(ServiceClientInterface::class);
        $clientMock->expects($this->once())
            ->method('DescribeSchedule')
            ->willReturn((new DescribeScheduleResponse()));
        $clientMock->expects($this->once())
            ->method('UpdateSchedule')
            ->with($this->callback(function (UpdateScheduleRequest $request) use ($testContext): bool {
                $testContext->request = $request;
                return true;
            }))
            ->willReturn(new UpdateScheduleResponse());
        $scheduleHandle = $this->createScheduleHandle(client: $clientMock);

        $scheduleHandle->update(function (ScheduleUpdateInput $input): ScheduleUpdate {
            $schedule = Schedule::new();
            $sa = EncodedCollection::fromValues(['foo' => 'bar']);
            return ScheduleUpdate::new($schedule)
                ->withSearchAttributes($sa);
        }, 'test-conflict-token');

        $this->assertTrue(isset($testContext->request));
        $this->assertSame('default', $testContext->request->getNamespace());
        $this->assertSame('test-id', $testContext->request->getScheduleId());
        $this->assertSame('test-identity', $testContext->request->getIdentity());
        $this->assertSame('test-conflict-token', $testContext->request->getConflictToken());
        $this->assertNotNull($testContext->request->getRequestId());
        $this->assertNotNull($testContext->request->getSchedule());
        // Search attributes
        $sa = EncodedCollection::fromPayloadCollection(
            $testContext->request->getSearchAttributes()->getIndexedFields(),
            DataConverter::createDefault(),
        )->getValues();
        $this->assertSame(['foo' => 'bar'], $sa);
    }

    public function testDescribe(): void
    {
        $testContext = new class {
            public DescribeScheduleRequest $request;
        };
        // Prepare mocks
        $clientMock = $this->createMock(ServiceClientInterface::class);
        $clientMock->expects($this->once())
            ->method('DescribeSchedule')
            ->with($this->callback(function (DescribeScheduleRequest $request) use ($testContext): bool {
                $testContext->request = $request;
                return true;
            }))
            ->willReturn((new DescribeScheduleResponse())->setConflictToken('test-conflict-token'));
        $scheduleHandle = $this->createScheduleHandle(
            client: $clientMock,
        );

        $result = $scheduleHandle->describe();

        $this->assertTrue(isset($testContext->request));
        $this->assertSame('default', $testContext->request->getNamespace());
        $this->assertSame('test-id', $testContext->request->getScheduleId());
        // Test result
        $this->assertSame('test-conflict-token', $result->conflictToken);
    }

    public function testDescribeUnwrapsStructuredCalendar(): void
    {
        $clientMock = $this->createMock(ServiceClientInterface::class);
        $clientMock->expects($this->once())
            ->method('DescribeSchedule')
            ->willReturn(
                (new DescribeScheduleResponse())->setSchedule(
                    (new ScheduleMessage())->setSpec(
                        (new ScheduleSpecMessage())
                            ->setTimezoneName('Europe/Moscow')
                            ->setStructuredCalendar([
                                (new StructuredCalendarSpecMessage())
                                    ->setComment('every minute')
                                    ->setSecond([(new Range())->setStart(0)->setEnd(0)->setStep(1)]),
                            ]),
                    ),
                ),
            );

        $spec = $this->createScheduleHandle(client: $clientMock)->describe()->schedule->spec;

        $this->assertSame('Europe/Moscow', $spec->timezoneName);
        $this->assertCount(1, $spec->structuredCalendarList);
        $this->assertSame('every minute', $spec->structuredCalendarList[0]->comment);
        $this->assertSame(0, $spec->structuredCalendarList[0]->seconds[0]->start);
        $this->assertSame(1, $spec->structuredCalendarList[0]->seconds[0]->step);
    }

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
        $clientMock = $this->createMock(ServiceClientInterface::class);
        $clientMock->expects($this->once())
            ->method('ListScheduleMatchingTimes')
            ->with($this->callback(function (ListSchedulesRequest $request) use ($testContext): bool {
                $testContext->request = $request;
                return true;
            }))
            ->willReturn((new ListScheduleMatchingTimesResponse())
                ->setStartTime(array_map(static fn(\DateTimeInterface $dateTime) => (new \Google\Protobuf\Timestamp())
                    ->setSeconds($dateTime->getTimestamp()), $resultList))
            );
        $scheduleHandle = $this->createScheduleHandle(
            client: $clientMock,
        );

        $result = $scheduleHandle->listScheduleMatchingTimes(
            new \DateTimeImmutable('2021-01-01'),
            new \DateTimeImmutable('2021-01-04'),
        );

        $this->assertTrue(isset($testContext->request));
        $this->assertSame('default', $testContext->request->getNamespace());
        $this->assertSame('test-id', $testContext->request->getScheduleId());
        // Test ListScheduleMatchingTimesRequest
        $this->assertSame('2021-01-01', $testContext->request->getStartTime()->toDateTime()->format('Y-m-d'));
        $this->assertSame('2021-01-04', $testContext->request->getEndTime()->toDateTime()->format('Y-m-d'));
        // Test result
        $this->assertInstanceOf(\Traversable::class, $result);
        $this->assertInstanceOf(\Countable::class, $result);
        $this->assertCount(4, $result);
        $this->assertEquals($resultList, \iterator_to_array($result));
    }

    public function testBackfillWithWrongArguments(): void
    {
        $scheduleHandle = $this->createScheduleHandle();

        $this->expectException(InvalidArgumentException::class);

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
            $clientOptions = $this->createMock(ClientOptions::class);
            $clientOptions->identity = 'test-identity';
        }
        return new ScheduleHandle(
            $client ?? $this->createMock(ServiceClientInterface::class),
            $clientOptions,
            $converter = ($converter ?? DataConverter::createDefault()),
            $marshaller ?? new Marshaller(new AttributeMapperFactory(new AttributeReader())),
            $protoConverter ?? new ProtoToArrayConverter($converter),
            $namespace,
            $id,
        );
    }
}
