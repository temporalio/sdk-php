<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Client\Mapper;

use Google\Protobuf\Duration;
use Google\Protobuf\Timestamp;
use Temporal\Api\Activity\V1\ActivityExecutionInfo;
use Temporal\Api\Activity\V1\ActivityExecutionListInfo;
use Temporal\Api\Common\V1\ActivityType;
use Temporal\Api\Common\V1\Priority as PriorityMessage;
use Temporal\Api\Common\V1\RetryPolicy;
use Temporal\Api\Deployment\V1\WorkerDeploymentVersion as WorkerDeploymentVersionMessage;
use Temporal\Api\Enums\V1\ActivityExecutionStatus as ActivityExecutionStatusEnum;
use Temporal\Api\Enums\V1\PendingActivityState as PendingActivityStateEnum;
use Temporal\Api\Failure\V1\ApplicationFailureInfo;
use Temporal\Api\Failure\V1\Failure;
use Temporal\Api\Sdk\V1\UserMetadata;
use Temporal\Client\Activity\ActivityExecutionStatus;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\EncodedValues;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Internal\Mapper\ActivityExecutionMapper;
use Temporal\Workflow\PendingActivityState;

final class ActivityExecutionMapperTestCase
{
    #[\Testo\Test]
    public function testFromInfo(): void
    {
        $converter = DataConverter::createDefault();
        $mapper = new ActivityExecutionMapper($converter, 'default');

        $description = $mapper->fromInfo(new ActivityExecutionInfo([
            'activity_id' => 'act-1',
            'run_id' => 'run-1',
            'activity_type' => new ActivityType(['name' => 'MyActivity']),
            'status' => ActivityExecutionStatusEnum::ACTIVITY_EXECUTION_STATUS_RUNNING,
            'run_state' => PendingActivityStateEnum::PENDING_ACTIVITY_STATE_STARTED,
            'task_queue' => 'queue',
            'schedule_to_close_timeout' => (new Duration())->setSeconds(60),
            'start_to_close_timeout' => (new Duration())->setSeconds(30),
            'heartbeat_timeout' => (new Duration())->setSeconds(5),
            'start_delay' => (new Duration())->setSeconds(2),
            'retry_policy' => (new RetryPolicy())->setMaximumAttempts(4)->setBackoffCoefficient(2.0),
            'priority' => (new PriorityMessage())->setPriorityKey(3),
            'heartbeat_details' => EncodedValues::fromValues(['progress'], $converter)->toPayloads(),
            'total_heartbeat_count' => 7,
            'attempt' => 2,
            'schedule_time' => new Timestamp(['seconds' => \strtotime('2021-01-01T00:00:00Z')]),
            'execution_time' => new Timestamp(['seconds' => \strtotime('2021-01-01T00:00:02Z')]),
            'last_attempt_complete_time' => new Timestamp(['seconds' => \strtotime('2021-01-01T00:00:10Z')]),
            'next_attempt_schedule_time' => new Timestamp(['seconds' => \strtotime('2021-01-01T00:00:20Z')]),
            'expiration_time' => new Timestamp(['seconds' => \strtotime('2021-01-01T00:01:00Z')]),
            'current_retry_interval' => (new Duration())->setSeconds(10),
            'last_failure' => (new Failure())
                ->setMessage('boom')
                ->setApplicationFailureInfo((new ApplicationFailureInfo())->setType('MyError')),
            'last_worker_identity' => 'worker-1',
            'last_deployment_version' => new WorkerDeploymentVersionMessage([
                'deployment_name' => 'deployment',
                'build_id' => 'build',
            ]),
            'canceled_reason' => 'stop',
            'user_metadata' => new UserMetadata([
                'summary' => $converter->toPayload('summary'),
                'details' => $converter->toPayload('details'),
            ]),
        ]));

        \Testo\Assert::same($description->info->activityId, 'act-1');
        \Testo\Assert::same($description->info->runId, 'run-1');
        \Testo\Assert::same($description->info->activityType, 'MyActivity');
        \Testo\Assert::same($description->info->status, ActivityExecutionStatus::Running);
        \Testo\Assert::same($description->info->executionTime?->format(\DATE_ATOM), '2021-01-01T00:00:02+00:00');
        \Testo\Assert::same($description->runState, PendingActivityState::Started);
        \Testo\Assert::same($description->attempt, 2);
        \Testo\Assert::same((int) $description->scheduleToCloseTimeout?->totalSeconds, 60);
        \Testo\Assert::null($description->scheduleToStartTimeout);
        \Testo\Assert::same((int) $description->startToCloseTimeout?->totalSeconds, 30);
        \Testo\Assert::same((int) $description->heartbeatTimeout?->totalSeconds, 5);
        \Testo\Assert::same((int) $description->startDelay?->totalSeconds, 2);
        \Testo\Assert::same($description->retryPolicy?->maximumAttempts, 4);
        \Testo\Assert::same($description->priority?->priorityKey, 3);
        \Testo\Assert::same($description->heartbeatDetails->getValue(0, 'string'), 'progress');
        \Testo\Assert::same($description->totalHeartbeatCount, 7);
        \Testo\Assert::same($description->lastAttemptCompleteTime?->format(\DATE_ATOM), '2021-01-01T00:00:10+00:00');
        \Testo\Assert::same($description->nextAttemptScheduleTime?->format(\DATE_ATOM), '2021-01-01T00:00:20+00:00');
        \Testo\Assert::same($description->expirationTime?->format(\DATE_ATOM), '2021-01-01T00:01:00+00:00');
        \Testo\Assert::same((int) $description->currentRetryInterval?->totalSeconds, 10);
        \Testo\Assert::instanceOf($description->lastFailure, ApplicationFailure::class);
        \Testo\Assert::same($description->lastWorkerIdentity, 'worker-1');
        \Testo\Assert::same($description->lastDeploymentVersion?->deploymentName, 'deployment');
        \Testo\Assert::same($description->lastDeploymentVersion?->buildId, 'build');
        \Testo\Assert::same($description->canceledReason, 'stop');
        \Testo\Assert::same($description->userMetadata->summary, 'summary');
        \Testo\Assert::same($description->userMetadata->details, 'details');
    }

    #[\Testo\Test]
    public function testUnknownEnumValuesBecomeUnspecified(): void
    {
        $description = (new ActivityExecutionMapper(DataConverter::createDefault(), 'default'))->fromInfo(
            (new ActivityExecutionInfo())->setStatus(999)->setRunState(999),
        );

        \Testo\Assert::same($description->info->status, ActivityExecutionStatus::Unspecified);
        \Testo\Assert::same($description->runState, PendingActivityState::Unspecified);
    }

    #[\Testo\Test]
    public function testFromListInfo(): void
    {
        $mapper = new ActivityExecutionMapper(DataConverter::createDefault(), 'default');

        $info = $mapper->fromListInfo(new ActivityExecutionListInfo([
            'activity_id' => 'act-1',
            'run_id' => 'run-1',
            'activity_type' => new ActivityType(['name' => 'MyActivity']),
            'status' => ActivityExecutionStatusEnum::ACTIVITY_EXECUTION_STATUS_COMPLETED,
            'task_queue' => 'queue',
            'execution_duration' => (new Duration())->setSeconds(3),
        ]));

        \Testo\Assert::same($info->activityId, 'act-1');
        \Testo\Assert::same($info->status, ActivityExecutionStatus::Completed);
        \Testo\Assert::same($info->taskQueue, 'queue');
        \Testo\Assert::same((int) $info->executionDuration?->totalSeconds, 3);
        \Testo\Assert::null($info->closeTime);
        \Testo\Assert::same($info->searchAttributes->count(), 0);
    }
}
