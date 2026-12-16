<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Schedule;

use Google\Protobuf\Timestamp;
use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\TestCase;
use Spiral\Attributes\AttributeReader;
use Temporal\Api\Schedule\V1\Schedule;
use Temporal\Api\Schedule\V1\ScheduleAction;
use Temporal\Api\Schedule\V1\ScheduleActionResult;
use Temporal\Api\Schedule\V1\ScheduleInfo;
use Temporal\Api\Schedule\V1\ScheduleListEntry as ScheduleListEntryMessage;
use Temporal\Api\Schedule\V1\ScheduleListInfo;
use Temporal\Api\Schedule\V1\SchedulePolicies;
use Temporal\Api\Schedule\V1\ScheduleSpec;
use Temporal\Api\Schedule\V1\ScheduleState;
use Temporal\Api\Workflow\V1\NewWorkflowExecutionInfo;
use Temporal\Api\Workflowservice\V1\DescribeScheduleResponse;
use Temporal\Client\Schedule\Info\ScheduleDescription;
use Temporal\Client\Schedule\Info\ScheduleListEntry;
use Temporal\Client\Schedule\Policy\ScheduleOverlapPolicy;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\DataConverterInterface;
use Temporal\Internal\Mapper\ScheduleMapper;
use Temporal\Internal\Marshaller\Mapper\AttributeMapperFactory;
use Temporal\Internal\Marshaller\Marshaller;
use Temporal\Internal\Marshaller\ProtoToArrayConverter;

#[CoversClass(ProtoToArrayConverter::class)]
final class ScheduleMissingFieldsTestCase extends TestCase
{
    private DataConverterInterface $converter;
    private Marshaller $marshaller;

    public function testMissingInfoIsReadAsEmptyInfo(): void
    {
        $info = $this->describe(new DescribeScheduleResponse())->info;

        $this->assertSame(0, $info->numActions);
        $this->assertSame([], $info->recentActions);
        $this->assertSame('1970-01-01T00:00:00+00:00', $info->createdAt->format(\DATE_ATOM));
        $this->assertNull($info->lastUpdateAt);
    }

    public function testMissingCreateTimeIsReadAsEpoch(): void
    {
        $info = $this->describe((new DescribeScheduleResponse())->setInfo(new ScheduleInfo()))->info;

        $this->assertSame('1970-01-01T00:00:00+00:00', $info->createdAt->format(\DATE_ATOM));
    }

    public function testMissingScheduleTimeIsReadAsEpoch(): void
    {
        $action = (new ScheduleActionResult())->setActualTime((new Timestamp())->setSeconds(1700000000));

        $result = $this->describeRecentAction($action);

        $this->assertSame('1970-01-01T00:00:00+00:00', $result->scheduleTime->format(\DATE_ATOM));
        $this->assertSame('2023-11-14T22:13:20+00:00', $result->actualTime->format(\DATE_ATOM));
    }

    public function testMissingActualTimeIsReadAsEpoch(): void
    {
        $action = (new ScheduleActionResult())->setScheduleTime((new Timestamp())->setSeconds(1700000000));

        $result = $this->describeRecentAction($action);

        $this->assertSame('2023-11-14T22:13:20+00:00', $result->scheduleTime->format(\DATE_ATOM));
        $this->assertSame('1970-01-01T00:00:00+00:00', $result->actualTime->format(\DATE_ATOM));
    }

    public function testMissingStartWorkflowResultIsReadAsEmptyIds(): void
    {
        $action = (new ScheduleActionResult())
            ->setScheduleTime(new Timestamp())
            ->setActualTime(new Timestamp());

        $execution = $this->describeRecentAction($action)->startWorkflowResult;

        $this->assertSame('', $execution->getID());
        $this->assertSame('', $execution->getRunID());
    }

    public function testMissingSpecIsReadAsEmptySpec(): void
    {
        $spec = $this->describeSchedule(new Schedule())->spec;

        $this->assertSame('', $spec->timezoneName);
        $this->assertSame([], $spec->structuredCalendarList);
        $this->assertNull($spec->startTime);
    }

    public function testMissingPoliciesAreReadAsDefaults(): void
    {
        $policies = $this->describeSchedule(new Schedule())->policies;

        $this->assertSame(ScheduleOverlapPolicy::Unspecified, $policies->overlapPolicy);
        $this->assertSame(0, $policies->catchupWindow->s);
        $this->assertFalse($policies->pauseOnFailure);
    }

    public function testMissingStateIsReadAsDefaults(): void
    {
        $state = $this->describeSchedule(new Schedule())->state;

        $this->assertSame('', $state->notes);
        $this->assertFalse($state->paused);
        $this->assertFalse($state->limitedActions);
        $this->assertSame(0, $state->remainingActions);
    }

    public function testMissingTaskQueueIsReadAsEmptyName(): void
    {
        $action = $this->describeSchedule($this->scheduleWithoutTaskQueue())->action;

        $this->assertSame('', $action->taskQueue->name);
    }

    public function testScheduleWithoutPoliciesConvertsToMessage(): void
    {
        $message = $this->toMessage(
            (new Schedule())->setSpec(new ScheduleSpec())->setState(new ScheduleState()),
        );

        $this->assertSame(0, $message->getPolicies()->getOverlapPolicy());
        $this->assertFalse($message->getPolicies()->getPauseOnFailure());
    }

    public function testScheduleWithoutStateConvertsToMessage(): void
    {
        $message = $this->toMessage(
            (new Schedule())->setSpec(new ScheduleSpec())->setPolicies(new SchedulePolicies()),
        );

        $this->assertSame('', $message->getState()->getNotes());
        $this->assertFalse($message->getState()->getPaused());
    }

    public function testScheduleWithoutTaskQueueConvertsToMessageWithEmptyTaskQueue(): void
    {
        $message = $this->toMessage($this->scheduleWithoutTaskQueue());

        $taskQueue = $message->getAction()->getStartWorkflow()->getTaskQueue();
        $this->assertNotNull($taskQueue);
        $this->assertSame('', $taskQueue->getName());
    }

    public function testMissingListInfoIsReadAsEmptyInfo(): void
    {
        $info = $this->listEntry(new ScheduleListEntryMessage())->info;

        $this->assertSame('', $info->notes);
        $this->assertFalse($info->paused);
        $this->assertSame('', $info->workflowType->name);
        $this->assertSame('', $info->spec->timezoneName);
        $this->assertSame([], $info->recentActions);
    }

    public function testMissingListSpecIsReadAsEmptySpec(): void
    {
        $entry = (new ScheduleListEntryMessage())->setInfo(new ScheduleListInfo());

        $info = $this->listEntry($entry)->info;

        $this->assertSame('', $info->spec->timezoneName);
        $this->assertSame([], $info->spec->structuredCalendarList);
    }

    public function testMissingListRecentActionFieldsAreReadAsDefaults(): void
    {
        $entry = (new ScheduleListEntryMessage())->setInfo(
            (new ScheduleListInfo())->setRecentActions([new ScheduleActionResult()]),
        );

        $action = $this->listEntry($entry)->info->recentActions[0];

        $this->assertSame('1970-01-01T00:00:00+00:00', $action->scheduleTime->format(\DATE_ATOM));
        $this->assertSame('1970-01-01T00:00:00+00:00', $action->actualTime->format(\DATE_ATOM));
        $this->assertSame('', $action->startWorkflowResult->getID());
    }

    protected function setUp(): void
    {
        $this->converter = DataConverter::createDefault();
        $this->marshaller = new Marshaller(new AttributeMapperFactory(new AttributeReader()));
        parent::setUp();
    }

    private function scheduleWithoutTaskQueue(): Schedule
    {
        return (new Schedule())
            ->setSpec(new ScheduleSpec())
            ->setPolicies(new SchedulePolicies())
            ->setState(new ScheduleState())
            ->setAction((new ScheduleAction())->setStartWorkflow(new NewWorkflowExecutionInfo()));
    }

    private function describe(DescribeScheduleResponse $response): ScheduleDescription
    {
        return $this->marshaller->unmarshal(
            (new ProtoToArrayConverter($this->converter))->convert($response),
            new ScheduleDescription(),
        );
    }

    private function describeSchedule(Schedule $schedule): \Temporal\Client\Schedule\Schedule
    {
        return $this->describe((new DescribeScheduleResponse())->setSchedule($schedule))->schedule;
    }

    private function describeRecentAction(
        ScheduleActionResult $action,
    ): \Temporal\Client\Schedule\Info\ScheduleActionResult {
        $info = (new ScheduleInfo())->setCreateTime(new Timestamp())->setRecentActions([$action]);

        return $this->describe((new DescribeScheduleResponse())->setInfo($info))->info->recentActions[0];
    }

    private function listEntry(ScheduleListEntryMessage $entry): ScheduleListEntry
    {
        return $this->marshaller->unmarshal(
            (new ProtoToArrayConverter($this->converter))->convert($entry),
            new ScheduleListEntry(),
        );
    }

    private function toMessage(Schedule $schedule): Schedule
    {
        return (new ScheduleMapper($this->converter, $this->marshaller))->toMessage($this->describeSchedule($schedule));
    }
}
