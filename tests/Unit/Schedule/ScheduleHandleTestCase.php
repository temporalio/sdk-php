<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Schedule;

use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\Attributes\DataProvider;
use Google\Protobuf\Duration;
use Spiral\Attributes\AttributeReader;
use Temporal\Api\Common\V1\Header;
use Temporal\Api\Common\V1\RetryPolicy;
use Temporal\Api\Common\V1\WorkflowType;
use Temporal\Api\Common\V1\Priority as PriorityMessage;
use Temporal\Api\Deployment\V1\Deployment as DeploymentMessage;
use Temporal\Api\Deployment\V1\WorkerDeploymentVersion as WorkerDeploymentVersionMessage;
use Temporal\Api\Schedule\V1\BackfillRequest;
use Temporal\Api\Schedule\V1\IntervalSpec as IntervalSpecMessage;
use Temporal\Api\Schedule\V1\Range;
use Temporal\Api\Schedule\V1\Schedule as ScheduleMessage;
use Temporal\Api\Schedule\V1\ScheduleAction as ScheduleActionMessage;
use Temporal\Api\Schedule\V1\SchedulePolicies as SchedulePoliciesMessage;
use Temporal\Api\Schedule\V1\ScheduleSpec as ScheduleSpecMessage;
use Temporal\Api\Schedule\V1\ScheduleState as ScheduleStateMessage;
use Temporal\Api\Schedule\V1\StructuredCalendarSpec as StructuredCalendarSpecMessage;
use Temporal\Api\Sdk\V1\UserMetadata;
use Temporal\Api\Taskqueue\V1\TaskQueue;
use Temporal\Api\Workflow\V1\NewWorkflowExecutionInfo;
use Temporal\Api\Sdk\V1\UserMetadata as UserMetadataMessage;
use Temporal\Api\Workflow\V1\VersioningOverride as VersioningOverrideMessage;
use Temporal\Api\Workflow\V1\VersioningOverride\OneTimeOverride;
use Temporal\Api\Workflow\V1\VersioningOverride\PinnedOverride;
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
use Temporal\Client\Schedule\Action\StartWorkflowAction;
use Temporal\Client\Schedule\BackfillPeriod;
use PHPUnit\Framework\TestCase;
use Temporal\Client\Schedule\Policy\ScheduleOverlapPolicy;
use Temporal\Client\Schedule\Schedule;
use Temporal\Client\Schedule\ScheduleHandle;
use Temporal\Client\Schedule\Update\ScheduleUpdate;
use Temporal\Client\Schedule\Update\ScheduleUpdateInput;
use Temporal\Common\Versioning\VersioningBehavior;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\DataConverterInterface;
use Temporal\DataConverter\EncodedCollection;
use Temporal\Exception\InvalidArgumentException;
use Temporal\Exception\MarshallerException;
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
            ->with($this->callback(fn (DeleteScheduleRequest $request) => $testContext->request = $request or true))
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
            ->with($this->callback(fn (PatchScheduleRequest $request) => $testContext->request = $request or true))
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
            ->with($this->callback(fn (PatchScheduleRequest $request) => $testContext->request = $request or true))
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
            ->with($this->callback(fn (PatchScheduleRequest $request) => $testContext->request = $request or true))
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
            ->with($this->callback(fn (PatchScheduleRequest $request) => $testContext->request = $request or true))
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
            ->with($this->callback(fn (UpdateScheduleRequest $request) => $testContext->request = $request or true))
            ->willReturn(new UpdateScheduleResponse());
        $scheduleHandle = $this->createScheduleHandle(client: $clientMock);

        $scheduleHandle->update(
            Schedule::new()->withAction(StartWorkflowAction::new('PingSite')),
            'test-conflict-token',
        );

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
            ->with($this->callback(fn (UpdateScheduleRequest $request) => $testContext->request = $request or true))
            ->willReturn(new UpdateScheduleResponse());
        $scheduleHandle = $this->createScheduleHandle(client: $clientMock);

        $scheduleHandle->update(function (ScheduleUpdateInput $input): ScheduleUpdate {
            $schedule = Schedule::new()->withAction(StartWorkflowAction::new('PingSite'));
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

    public function testUpdateKeepsDurationsOfDescribedSchedule(): void
    {
        $testContext = new class {
            public UpdateScheduleRequest $request;
        };
        $clientMock = $this->createMock(ServiceClientInterface::class);
        $clientMock->expects($this->once())
            ->method('DescribeSchedule')
            ->willReturn((new DescribeScheduleResponse())->setSchedule(
                (new ScheduleMessage())
                    ->setSpec((new ScheduleSpecMessage())->setInterval([
                        (new IntervalSpecMessage())->setInterval((new Duration())->setSeconds(40 * 86400)),
                    ]))
                    ->setAction($this->startWorkflowActionMessage())
                    ->setPolicies((new SchedulePoliciesMessage())->setCatchupWindow(
                        (new Duration())->setSeconds(365 * 86400),
                    ))
                    ->setState(new ScheduleStateMessage()),
            ));
        $clientMock->expects($this->once())
            ->method('UpdateSchedule')
            ->with($this->callback(fn (UpdateScheduleRequest $request) => $testContext->request = $request or true))
            ->willReturn(new UpdateScheduleResponse());
        $scheduleHandle = $this->createScheduleHandle(client: $clientMock);

        $scheduleHandle->update(
            static fn(ScheduleUpdateInput $input): ScheduleUpdate => ScheduleUpdate::new($input->description->schedule),
        );

        $schedule = $testContext->request->getSchedule();
        $this->assertSame(40 * 86400, (int) $schedule->getSpec()->getInterval()[0]->getInterval()->getSeconds());
        $this->assertSame(365 * 86400, (int) $schedule->getPolicies()->getCatchupWindow()->getSeconds());
    }

    public static function provideVersioningOverrides(): iterable
    {
        $version = (new WorkerDeploymentVersionMessage())->setDeploymentName('deployment')->setBuildId('build.1');
        $pinnedOverride = (new PinnedOverride())->setBehavior(VersioningBehavior::Pinned->value)->setVersion($version);
        $pinned = (new VersioningOverrideMessage())
            ->setBehavior(VersioningBehavior::Pinned->value)
            ->setPinnedVersion('deployment.build.1')
            ->setPinned($pinnedOverride);
        $autoUpgrade = (new VersioningOverrideMessage())
            ->setBehavior(VersioningBehavior::AutoUpgrade->value)
            ->setAutoUpgrade(true);
        $oneTime = (new VersioningOverrideMessage())->setOneTime(
            (new OneTimeOverride())->setTargetDeploymentVersion($version),
        );

        yield 'pinned' => [(new VersioningOverrideMessage())->setPinned($pinnedOverride), $pinned];
        yield 'auto upgrade' => [(new VersioningOverrideMessage())->setAutoUpgrade(true), $autoUpgrade];
        yield 'one time' => [$oneTime, $oneTime];
        yield 'legacy pinned version' => [
            (new VersioningOverrideMessage())
                ->setBehavior(VersioningBehavior::Pinned->value)
                ->setPinnedVersion('deployment.build.1'),
            $pinned,
        ];
        yield 'legacy pinned deployment' => [
            (new VersioningOverrideMessage())
                ->setBehavior(VersioningBehavior::Pinned->value)
                ->setDeployment((new DeploymentMessage())->setSeriesName('deployment')->setBuildId('build.1')),
            $pinned,
        ];
        yield 'legacy auto upgrade' => [
            (new VersioningOverrideMessage())->setBehavior(VersioningBehavior::AutoUpgrade->value),
            $autoUpgrade,
        ];
    }

    #[DataProvider('provideVersioningOverrides')]
    public function testUpdateKeepsVersioningOverride(
        VersioningOverrideMessage $described,
        VersioningOverrideMessage $expected,
    ): void {
        $response = $this->describeResponseWithoutUserMetadata();
        $response->getSchedule()->getAction()->getStartWorkflow()->setVersioningOverride($described);

        $action = $this->updateWithoutChanges($response)->getAction()->getStartWorkflow();

        $this->assertSame(
            $expected->serializeToJsonString(),
            $action->getVersioningOverride()?->serializeToJsonString(),
        );
    }

    public function testUpdateKeepsPriority(): void
    {
        $response = $this->describeResponseWithoutUserMetadata();
        $response->getSchedule()->getAction()->getStartWorkflow()->setPriority(
            (new PriorityMessage())->setPriorityKey(2)->setFairnessKey('tenant')->setFairnessWeight(3.5),
        );

        $priority = $this->updateWithoutChanges($response)->getAction()->getStartWorkflow()->getPriority();

        $this->assertSame(2, $priority?->getPriorityKey());
        $this->assertSame('tenant', $priority->getFairnessKey());
        $this->assertSame(3.5, $priority->getFairnessWeight());
    }

    public function testUpdateDoesNotAddPriorityAndVersioningOverride(): void
    {
        $action = $this->updateWithoutChanges($this->describeResponseWithoutUserMetadata())
            ->getAction()
            ->getStartWorkflow();

        $this->assertNull($action->getPriority());
        $this->assertNull($action->getVersioningOverride());
    }

    public function testUpdateKeepsOriginalWorkflowIdPolicy(): void
    {
        $response = $this->describeResponseWithoutUserMetadata();
        $response->getSchedule()->getPolicies()->setKeepOriginalWorkflowId(true);

        $this->assertTrue($this->updateWithoutChanges($response)->getPolicies()->getKeepOriginalWorkflowId());
    }

    public function testUpdateKeepsAbsentRetryPolicyOfDescribedSchedule(): void
    {
        $startWorkflow = $this->updateWithDescribedSchedule($this->createStartWorkflowMessage());

        $this->assertFalse($startWorkflow->hasRetryPolicy());
    }

    public function testUpdateKeepsRetryPolicyOfDescribedSchedule(): void
    {
        $startWorkflow = $this->updateWithDescribedSchedule(
            $this->createStartWorkflowMessage()->setRetryPolicy(
                (new RetryPolicy())
                    ->setInitialInterval((new Duration())->setSeconds(5))
                    ->setBackoffCoefficient(1.5)
                    ->setMaximumInterval((new Duration())->setSeconds(50))
                    ->setMaximumAttempts(3)
                    ->setNonRetryableErrorTypes(['TypeA', 'TypeB']),
            ),
        );

        $retryPolicy = $startWorkflow->getRetryPolicy();
        $this->assertSame(5, (int) $retryPolicy->getInitialInterval()->getSeconds());
        $this->assertSame(1.5, $retryPolicy->getBackoffCoefficient());
        $this->assertSame(50, (int) $retryPolicy->getMaximumInterval()->getSeconds());
        $this->assertSame(3, $retryPolicy->getMaximumAttempts());
        $this->assertSame(['TypeA', 'TypeB'], \iterator_to_array($retryPolicy->getNonRetryableErrorTypes()));
    }

    public function testUpdatePreservesPriorityAndPinnedVersioningOverride(): void
    {
        $testContext = new class {
            public UpdateScheduleRequest $request;
        };
        $converter = DataConverter::createDefault();
        $emptyPayload = $converter->toPayload('');
        $clientMock = $this->createMock(ServiceClientInterface::class);
        $clientMock->expects($this->once())
            ->method('DescribeSchedule')
            ->willReturn((new DescribeScheduleResponse())->setSchedule(
                (new ScheduleMessage())
                    ->setSpec(new ScheduleSpecMessage())
                    ->setPolicies(new SchedulePoliciesMessage())
                    ->setState(new ScheduleStateMessage())
                    ->setAction(
                        (new ScheduleActionMessage())->setStartWorkflow(
                            (new NewWorkflowExecutionInfo())
                                ->setWorkflowId('wf-id')
                                ->setWorkflowType((new WorkflowType())->setName('MyWorkflow'))
                                ->setTaskQueue((new TaskQueue())->setName('default'))
                                ->setHeader(new Header())
                                ->setUserMetadata((new UserMetadataMessage())->setSummary($emptyPayload)->setDetails($emptyPayload))
                                ->setPriority(
                                    (new PriorityMessage())
                                        ->setPriorityKey(2)
                                        ->setFairnessKey('tenant-a')
                                        ->setFairnessWeight(3.5),
                                )
                                ->setVersioningOverride(
                                    (new VersioningOverrideMessage())->setPinned(
                                        (new PinnedOverride())
                                            ->setBehavior(\Temporal\Common\Versioning\VersioningBehavior::Pinned->value)
                                            ->setVersion(
                                                (new WorkerDeploymentVersionMessage())
                                                    ->setDeploymentName('my-deployment')
                                                    ->setBuildId('v1'),
                                            ),
                                    ),
                                ),
                        ),
                    ),
            ));
        $clientMock->expects($this->once())
            ->method('UpdateSchedule')
            ->with($this->callback(fn (UpdateScheduleRequest $request) => $testContext->request = $request or true))
            ->willReturn(new UpdateScheduleResponse());
        $scheduleHandle = $this->createScheduleHandle(client: $clientMock);

        $scheduleHandle->update(
            static fn(ScheduleUpdateInput $input): ScheduleUpdate => ScheduleUpdate::new($input->description->schedule),
        );

        $startWorkflow = $testContext->request->getSchedule()->getAction()->getStartWorkflow();
        $this->assertNotNull($startWorkflow);

        $priority = $startWorkflow->getPriority();
        $this->assertNotNull($priority);
        $this->assertSame(2, $priority->getPriorityKey());
        $this->assertSame('tenant-a', $priority->getFairnessKey());
        $this->assertSame(3.5, $priority->getFairnessWeight());

        $override = $startWorkflow->getVersioningOverride();
        $this->assertNotNull($override);
        $this->assertNotNull($override->getPinned());
        $this->assertSame('my-deployment', $override->getPinned()->getVersion()->getDeploymentName());
        $this->assertSame('v1', $override->getPinned()->getVersion()->getBuildId());
    }

    public function testUpdatePreservesAutoUpgradeVersioningOverride(): void
    {
        $testContext = new class {
            public UpdateScheduleRequest $request;
        };
        $converter = DataConverter::createDefault();
        $emptyPayload = $converter->toPayload('');
        $clientMock = $this->createMock(ServiceClientInterface::class);
        $clientMock->expects($this->once())
            ->method('DescribeSchedule')
            ->willReturn((new DescribeScheduleResponse())->setSchedule(
                (new ScheduleMessage())
                    ->setSpec(new ScheduleSpecMessage())
                    ->setPolicies(new SchedulePoliciesMessage())
                    ->setState(new ScheduleStateMessage())
                    ->setAction(
                        (new ScheduleActionMessage())->setStartWorkflow(
                            (new NewWorkflowExecutionInfo())
                                ->setWorkflowId('wf-id')
                                ->setWorkflowType((new WorkflowType())->setName('MyWorkflow'))
                                ->setTaskQueue((new TaskQueue())->setName('default'))
                                ->setHeader(new Header())
                                ->setUserMetadata((new UserMetadataMessage())->setSummary($emptyPayload)->setDetails($emptyPayload))
                                ->setVersioningOverride(
                                    (new VersioningOverrideMessage())->setAutoUpgrade(true),
                                ),
                        ),
                    ),
            ));
        $clientMock->expects($this->once())
            ->method('UpdateSchedule')
            ->with($this->callback(fn (UpdateScheduleRequest $request) => $testContext->request = $request or true))
            ->willReturn(new UpdateScheduleResponse());
        $scheduleHandle = $this->createScheduleHandle(client: $clientMock);

        $scheduleHandle->update(
            static fn(ScheduleUpdateInput $input): ScheduleUpdate => ScheduleUpdate::new($input->description->schedule),
        );

        $startWorkflow = $testContext->request->getSchedule()->getAction()->getStartWorkflow();
        $this->assertNotNull($startWorkflow);
        $this->assertNull($startWorkflow->getPriority());

        $override = $startWorkflow->getVersioningOverride();
        $this->assertNotNull($override);
        $this->assertTrue($override->getAutoUpgrade());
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
            ->with($this->callback(fn (DescribeScheduleRequest $request) => $testContext->request = $request or true))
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
                    )->setAction($this->startWorkflowActionMessage()),
                ),
            );

        $spec = $this->createScheduleHandle(client: $clientMock)->describe()->schedule->spec;

        $this->assertSame('Europe/Moscow', $spec->timezoneName);
        $this->assertCount(1, $spec->structuredCalendarList);
        $this->assertSame('every minute', $spec->structuredCalendarList[0]->comment);
        $this->assertSame(0, $spec->structuredCalendarList[0]->seconds[0]->start);
        $this->assertSame(1, $spec->structuredCalendarList[0]->seconds[0]->step);
    }

    public function testDescribeReadsMissingUserMetadataAsEmptyStrings(): void
    {
        $clientMock = $this->createMock(ServiceClientInterface::class);
        $clientMock->expects($this->once())
            ->method('DescribeSchedule')
            ->willReturn($this->describeResponseWithoutUserMetadata());

        $description = $this->createScheduleHandle(client: $clientMock)->describe();

        $this->assertSame('', $description->schedule->action->userMetadata->summary);
        $this->assertSame('', $description->schedule->action->userMetadata->details);
    }

    public function testUpdateUsingClosureAcceptsScheduleWithoutUserMetadata(): void
    {
        $testContext = new class {
            public UpdateScheduleRequest $request;
        };
        $clientMock = $this->createMock(ServiceClientInterface::class);
        $clientMock->expects($this->once())
            ->method('DescribeSchedule')
            ->willReturn($this->describeResponseWithoutUserMetadata());
        $clientMock->expects($this->once())
            ->method('UpdateSchedule')
            ->willReturnCallback(static function (UpdateScheduleRequest $request) use ($testContext): UpdateScheduleResponse {
                $testContext->request = $request;
                return new UpdateScheduleResponse();
            });

        $this->createScheduleHandle(client: $clientMock)->update(
            static fn(ScheduleUpdateInput $input): ScheduleUpdate => ScheduleUpdate::new($input->description->schedule),
        );

        $action = $testContext->request->getSchedule()->getAction()->getStartWorkflow();
        $this->assertNull($action->getUserMetadata());
    }

    public function testDescribeRejectsScheduleWithoutAction(): void
    {
        $response = new DescribeScheduleResponse();
        $response->mergeFromJsonString(<<<'JSON'
            {
                "schedule": {
                    "spec": {"interval": [{"interval": "3600s", "phase": "0s"}], "jitter": "0s"},
                    "action": {},
                    "policies": {"overlapPolicy": "SCHEDULE_OVERLAP_POLICY_SKIP", "catchupWindow": "60s"},
                    "state": {"notes": "no action yet", "paused": true}
                },
                "info": {
                    "futureActionTimes": ["2026-12-16T06:00:00Z"],
                    "createTime": "2026-12-16T05:50:52.310011Z"
                },
                "conflictToken": "AAAAAAAAAAE="
            }
            JSON);
        $clientMock = $this->createMock(ServiceClientInterface::class);
        $clientMock->expects($this->once())
            ->method('DescribeSchedule')
            ->willReturn($response);

        try {
            $this->createScheduleHandle(client: $clientMock)->describe();
            $this->fail('The schedule without an action must be rejected.');
        } catch (MarshallerException $e) {
            $this->assertSame(
                'Unable to unmarshal field `schedule` of class Temporal\Client\Schedule\Info\ScheduleDescription',
                $e->getMessage(),
            );
            $fieldError = $e->getPrevious();
            $this->assertSame(MarshallerException::class, $fieldError::class);
            $this->assertSame(
                'Unable to unmarshal field `action` of class Temporal\Client\Schedule\Schedule',
                $fieldError->getMessage(),
            );
            $cause = $fieldError->getPrevious();
            $this->assertSame(\InvalidArgumentException::class, $cause::class);
            $this->assertSame(
                'Unable to detect OneOf case for non-nullable type `Temporal\Client\Schedule\Action\ScheduleAction`.',
                $cause->getMessage(),
            );
        }
    }

    public function testUpdateRejectsScheduleWithoutAction(): void
    {
        $clientMock = $this->createMock(ServiceClientInterface::class);
        $clientMock->expects($this->never())->method('UpdateSchedule');

        try {
            $this->createScheduleHandle(client: $clientMock)->update(Schedule::new());
            $this->fail('The schedule without an action must be rejected.');
        } catch (\InvalidArgumentException $e) {
            $this->assertSame('Schedule action is required.', $e->getMessage());
        }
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
            ->with($this->callback(fn (ListSchedulesRequest $request) => $testContext->request = $request or true))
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

    public function testBackfillKeepsSubSecondTime(): void
    {
        $testContext = new class {
            public PatchScheduleRequest $request;
        };
        $clientMock = $this->createMock(ServiceClientInterface::class);
        $clientMock->expects($this->once())
            ->method('PatchSchedule')
            ->with($this->callback(fn (PatchScheduleRequest $request) => $testContext->request = $request or true))
            ->willReturn(new PatchScheduleResponse());
        $scheduleHandle = $this->createScheduleHandle(
            client: $clientMock,
        );

        $scheduleHandle->backfill([
            BackfillPeriod::new('@1700000000.005', '@1700000060.5'),
        ]);

        $backfill = $testContext->request->getPatch()->getBackfillRequest()[0];
        $this->assertSame([1700000000, 5_000_000], [$backfill->getStartTime()->getSeconds(), $backfill->getStartTime()->getNanos()]);
        $this->assertSame([1700000060, 500_000_000], [$backfill->getEndTime()->getSeconds(), $backfill->getEndTime()->getNanos()]);
    }

    public function testListScheduleMatchingTimesKeepsSubSecondTime(): void
    {
        $testContext = new class {
            public ListSchedulesRequest $request;
        };
        $clientMock = $this->createMock(ServiceClientInterface::class);
        $clientMock->expects($this->once())
            ->method('ListScheduleMatchingTimes')
            ->with($this->callback(fn (ListSchedulesRequest $request) => $testContext->request = $request or true))
            ->willReturn((new ListScheduleMatchingTimesResponse())->setStartTime([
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
        $this->assertSame([1700000000, 5_000_000], [$request->getStartTime()->getSeconds(), $request->getStartTime()->getNanos()]);
        $this->assertSame([1700000060, 500_000_000], [$request->getEndTime()->getSeconds(), $request->getEndTime()->getNanos()]);
        $this->assertSame(['1700000030.300000'], \array_map(
            static fn(\DateTimeImmutable $time): string => $time->format('U.u'),
            \iterator_to_array($result),
        ));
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

    private function describeResponseWithoutUserMetadata(): DescribeScheduleResponse
    {
        return (new DescribeScheduleResponse())->setSchedule(
            (new ScheduleMessage())
                ->setSpec(new ScheduleSpecMessage())
                ->setAction($this->startWorkflowActionMessage())
                ->setPolicies(new SchedulePoliciesMessage())
                ->setState(new ScheduleStateMessage()),
        );
    }

    private function updateWithoutChanges(DescribeScheduleResponse $described): ScheduleMessage
    {
        $updated = null;
        $clientMock = $this->createMock(ServiceClientInterface::class);
        $clientMock->method('DescribeSchedule')->willReturn($described);
        $clientMock->expects($this->once())
            ->method('UpdateSchedule')
            ->willReturnCallback(static function (UpdateScheduleRequest $request) use (&$updated): UpdateScheduleResponse {
                $updated = $request->getSchedule();
                return new UpdateScheduleResponse();
            });

        $this->createScheduleHandle(client: $clientMock)->update(
            static fn(ScheduleUpdateInput $input): ScheduleUpdate => ScheduleUpdate::new($input->description->schedule),
        );

        return $updated;
    }

    private function startWorkflowActionMessage(): ScheduleActionMessage
    {
        return (new ScheduleActionMessage())->setStartWorkflow(
            (new NewWorkflowExecutionInfo())
                ->setWorkflowId('workflow-id')
                ->setWorkflowType(new WorkflowType(['name' => 'workflow-type']))
                ->setTaskQueue(new TaskQueue(['name' => 'task-queue']))
                ->setHeader(new Header()),
        );
    }

    private function createStartWorkflowMessage(): NewWorkflowExecutionInfo
    {
        $converter = DataConverter::createDefault();

        return (new NewWorkflowExecutionInfo())
            ->setWorkflowId('workflow-id')
            ->setWorkflowType((new WorkflowType())->setName('PingSite'))
            ->setTaskQueue((new TaskQueue())->setName('default'))
            ->setHeader(new Header())
            ->setUserMetadata(
                (new UserMetadata())
                    ->setSummary($converter->toPayload('summary'))
                    ->setDetails($converter->toPayload('details')),
            );
    }

    private function updateWithDescribedSchedule(NewWorkflowExecutionInfo $startWorkflow): NewWorkflowExecutionInfo
    {
        $testContext = new class {
            public UpdateScheduleRequest $request;
        };
        $clientMock = $this->createMock(ServiceClientInterface::class);
        $clientMock->expects($this->once())
            ->method('DescribeSchedule')
            ->willReturn((new DescribeScheduleResponse())->setSchedule(
                (new ScheduleMessage())
                    ->setAction((new ScheduleActionMessage())->setStartWorkflow($startWorkflow))
                    ->setSpec(new ScheduleSpecMessage())
                    ->setPolicies(new SchedulePoliciesMessage())
                    ->setState(new ScheduleStateMessage()),
            ));
        $clientMock->expects($this->once())
            ->method('UpdateSchedule')
            ->willReturnCallback(static function (UpdateScheduleRequest $request) use ($testContext): UpdateScheduleResponse {
                $testContext->request = $request;
                return new UpdateScheduleResponse();
            });

        $this->createScheduleHandle(client: $clientMock)->update(
            static fn(ScheduleUpdateInput $input): ScheduleUpdate => ScheduleUpdate::new($input->description->schedule),
        );

        return $testContext->request->getSchedule()->getAction()->getStartWorkflow();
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
