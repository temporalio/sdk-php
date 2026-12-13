<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Client\Mapper;

use Google\Protobuf\Duration;
use Google\Protobuf\Timestamp;
use Temporal\Api\Activity\V1\ActivityOptions as ActivityOptionsMessage;
use Temporal\Api\Common\V1\ActivityType;
use Temporal\Api\Common\V1\Priority as PriorityMessage;
use Temporal\Api\Common\V1\RetryPolicy;
use Temporal\Api\Deployment\V1\WorkerDeploymentVersion as WorkerDeploymentVersionMessage;
use Temporal\Api\Enums\V1\PendingActivityState as PendingActivityStateEnum;
use Temporal\Api\Failure\V1\ApplicationFailureInfo;
use Temporal\Api\Failure\V1\Failure;
use Temporal\Api\Taskqueue\V1\TaskQueue as TaskQueueMessage;
use Temporal\Api\Workflow\V1\PendingActivityInfo;
use Temporal\Api\Workflow\V1\PendingActivityInfo\PauseInfo;
use Temporal\Api\Workflow\V1\PendingActivityInfo\PauseInfo\Manual;
use Temporal\Api\Workflow\V1\PendingActivityInfo\PauseInfo\Rule;
use Temporal\Api\Common\V1\Payload;
use Temporal\DataConverter\ActivitySerializationContext;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\EncodedValues;
use Temporal\DataConverter\PayloadConverterInterface;
use Temporal\DataConverter\SerializationContext;
use Temporal\DataConverter\SerializationContextAwareInterface;
use Temporal\DataConverter\Type;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Internal\Mapper\PendingActivityInfoMapper;
use Temporal\Workflow\PendingActivityState;

final class PendingActivityInfoMapperTestCase
{
    #[\Testo\Test]
    public function testFromMessageFullyPopulated(): void
    {
        $converter = DataConverter::createDefault();
        $mapper = new PendingActivityInfoMapper($converter, 'default', 'wf-1');

        $info = $mapper->fromMessage(
            new PendingActivityInfo([
                'activity_id' => 'act-1',
                'activity_type' => new ActivityType(['name' => 'MyActivity']),
                'state' => PendingActivityStateEnum::PENDING_ACTIVITY_STATE_PAUSED,
                'heartbeat_details' => EncodedValues::fromValues(['hb-progress'], $converter)->toPayloads(),
                'last_heartbeat_time' => new Timestamp(['seconds' => \strtotime('2021-01-01T00:00:00.000000Z')]),
                'last_started_time' => new Timestamp(['seconds' => \strtotime('2021-01-02T00:00:00.000000Z')]),
                'attempt' => 3,
                'maximum_attempts' => 7,
                'scheduled_time' => new Timestamp(['seconds' => \strtotime('2021-01-03T00:00:00.000000Z')]),
                'expiration_time' => new Timestamp(['seconds' => \strtotime('2021-01-04T00:00:00.000000Z')]),
                'last_failure' => (new Failure())
                    ->setMessage('boom')
                    ->setApplicationFailureInfo((new ApplicationFailureInfo())->setType('MyError')),
                'last_worker_identity' => 'worker-42',
                'current_retry_interval' => (new Duration())->setSeconds(5),
                'last_attempt_complete_time' => new Timestamp(['seconds' => \strtotime('2021-01-05T00:00:00.000000Z')]),
                'next_attempt_schedule_time' => new Timestamp(['seconds' => \strtotime('2021-01-06T00:00:00.000000Z')]),
                'paused' => true,
                'last_deployment_version' => (new WorkerDeploymentVersionMessage())
                    ->setDeploymentName('dep')
                    ->setBuildId('bid'),
                'priority' => (new PriorityMessage())
                    ->setPriorityKey(3)
                    ->setFairnessKey('tenant')
                    ->setFairnessWeight(0.5),
                'pause_info' => (new PauseInfo())
                    ->setPauseTime(new Timestamp(['seconds' => \strtotime('2021-01-07T00:00:00.000000Z')]))
                    ->setManual((new Manual())->setIdentity('admin')->setReason('maintenance')),
                'activity_options' => (new ActivityOptionsMessage())
                    ->setTaskQueue((new TaskQueueMessage())->setName('my-tq'))
                    ->setScheduleToCloseTimeout((new Duration())->setSeconds(10))
                    ->setScheduleToStartTimeout((new Duration())->setSeconds(2))
                    ->setStartToCloseTimeout((new Duration())->setSeconds(8))
                    ->setHeartbeatTimeout((new Duration())->setSeconds(1))
                    ->setRetryPolicy(
                        (new RetryPolicy())
                            ->setInitialInterval((new Duration())->setSeconds(1))
                            ->setBackoffCoefficient(2.0)
                            ->setMaximumInterval((new Duration())->setSeconds(50))
                            ->setMaximumAttempts(5)
                            ->setNonRetryableErrorTypes(['TypeA', 'TypeB']),
                    ),
            ]),
        );

        \Testo\Assert::same($info->activityId, 'act-1');
        \Testo\Assert::same($info->activityType->name, 'MyActivity');
        \Testo\Assert::same($info->state, PendingActivityState::Paused);
        \Testo\Assert::same($info->heartbeatDetails->getValues(), ['hb-progress']);
        \Testo\Assert::same($info->lastHeartbeatTime->format('Y-m-d\TH:i:s.u\Z'), '2021-01-01T00:00:00.000000Z');
        \Testo\Assert::same($info->lastStartedTime->format('Y-m-d\TH:i:s.u\Z'), '2021-01-02T00:00:00.000000Z');
        \Testo\Assert::same($info->attempt, 3);
        \Testo\Assert::same($info->maximumAttempts, 7);
        \Testo\Assert::same($info->scheduledTime->format('Y-m-d\TH:i:s.u\Z'), '2021-01-03T00:00:00.000000Z');
        \Testo\Assert::same($info->expirationTime->format('Y-m-d\TH:i:s.u\Z'), '2021-01-04T00:00:00.000000Z');

        \Testo\Assert::instanceOf($info->lastFailure, ApplicationFailure::class);
        \Testo\Assert::same($info->lastFailure->getType(), 'MyError');

        \Testo\Assert::same($info->lastWorkerIdentity, 'worker-42');
        \Testo\Assert::same($info->currentRetryInterval->s, 5);
        \Testo\Assert::same($info->lastAttemptCompleteTime->format('Y-m-d\TH:i:s.u\Z'), '2021-01-05T00:00:00.000000Z');
        \Testo\Assert::same($info->nextAttemptScheduleTime->format('Y-m-d\TH:i:s.u\Z'), '2021-01-06T00:00:00.000000Z');
        \Testo\Assert::true($info->paused);

        \Testo\Assert::notNull($info->lastDeploymentVersion);
        \Testo\Assert::same($info->lastDeploymentVersion->deploymentName, 'dep');
        \Testo\Assert::same($info->lastDeploymentVersion->buildId, 'bid');

        \Testo\Assert::notNull($info->priority);
        \Testo\Assert::same($info->priority->priorityKey, 3);
        \Testo\Assert::same($info->priority->fairnessKey, 'tenant');
        \Testo\Assert::same($info->priority->fairnessWeight, 0.5);

        \Testo\Assert::notNull($info->pauseInfo);
        \Testo\Assert::same($info->pauseInfo->pauseTime->format('Y-m-d\TH:i:s.u\Z'), '2021-01-07T00:00:00.000000Z');
        \Testo\Assert::notNull($info->pauseInfo->manual);
        \Testo\Assert::same($info->pauseInfo->manual->identity, 'admin');
        \Testo\Assert::same($info->pauseInfo->manual->reason, 'maintenance');
        \Testo\Assert::null($info->pauseInfo->rule);

        \Testo\Assert::notNull($info->activityOptions);
        \Testo\Assert::same($info->activityOptions->taskQueue, 'my-tq');
        \Testo\Assert::same($info->activityOptions->scheduleToCloseTimeout->s, 10);
        \Testo\Assert::same($info->activityOptions->scheduleToStartTimeout->s, 2);
        \Testo\Assert::same($info->activityOptions->startToCloseTimeout->s, 8);
        \Testo\Assert::same($info->activityOptions->heartbeatTimeout->s, 1);

        \Testo\Assert::notNull($info->activityOptions->retryPolicy);
        \Testo\Assert::same($info->activityOptions->retryPolicy->initialInterval->s, 1);
        \Testo\Assert::same($info->activityOptions->retryPolicy->backoffCoefficient, 2.0);
        \Testo\Assert::same($info->activityOptions->retryPolicy->maximumInterval->s, 50);
        \Testo\Assert::same($info->activityOptions->retryPolicy->maximumAttempts, 5);
        \Testo\Assert::same($info->activityOptions->retryPolicy->nonRetryableErrorTypes, ['TypeA', 'TypeB']);
    }

    #[\Testo\Test]
    public function testFromMessageMinimal(): void
    {
        $mapper = new PendingActivityInfoMapper(DataConverter::createDefault(), 'default', 'wf-1');

        $info = $mapper->fromMessage(new PendingActivityInfo());

        \Testo\Assert::same($info->activityId, '');
        \Testo\Assert::same($info->activityType->name, '');
        \Testo\Assert::same($info->state, PendingActivityState::Unspecified);
        \Testo\Assert::same($info->heartbeatDetails->getValues(), []);
        \Testo\Assert::null($info->lastHeartbeatTime);
        \Testo\Assert::null($info->lastStartedTime);
        \Testo\Assert::same($info->attempt, 0);
        \Testo\Assert::same($info->maximumAttempts, 0);
        \Testo\Assert::null($info->scheduledTime);
        \Testo\Assert::null($info->expirationTime);
        \Testo\Assert::null($info->lastFailure);
        \Testo\Assert::same($info->lastWorkerIdentity, '');
        \Testo\Assert::null($info->currentRetryInterval);
        \Testo\Assert::null($info->lastAttemptCompleteTime);
        \Testo\Assert::null($info->nextAttemptScheduleTime);
        \Testo\Assert::false($info->paused);
        \Testo\Assert::null($info->lastDeploymentVersion);
        \Testo\Assert::null($info->priority);
        \Testo\Assert::null($info->pauseInfo);
        \Testo\Assert::null($info->activityOptions);
    }

    #[\Testo\Test]
    public function testPauseInfoByRule(): void
    {
        $mapper = new PendingActivityInfoMapper(DataConverter::createDefault(), 'default', 'wf-1');

        $info = $mapper->fromMessage(
            new PendingActivityInfo([
                'pause_info' => (new PauseInfo())
                    ->setRule(
                        (new Rule())
                            ->setRuleId('rule-1')
                            ->setIdentity('system')
                            ->setReason('flaky activity'),
                    ),
            ]),
        );

        \Testo\Assert::notNull($info->pauseInfo);
        \Testo\Assert::null($info->pauseInfo->pauseTime);
        \Testo\Assert::null($info->pauseInfo->manual);
        \Testo\Assert::notNull($info->pauseInfo->rule);
        \Testo\Assert::same($info->pauseInfo->rule->ruleId, 'rule-1');
        \Testo\Assert::same($info->pauseInfo->rule->identity, 'system');
        \Testo\Assert::same($info->pauseInfo->rule->reason, 'flaky activity');
    }

    #[\Testo\Test]
    public function testHeartbeatDetailsDecodeWithActivityContext(): void
    {
        $converter = new DataConverter(new ActivityContextSigningConverter());

        $signingConverter = $converter->withSerializationContext(new ActivitySerializationContext(
            namespace: 'default',
            workflowId: 'wf-1',
            activityType: 'MyActivity',
            taskQueue: 'my-tq',
        ));
        $signed = EncodedValues::fromValues(['hb-progress'], $signingConverter);

        $mapper = new PendingActivityInfoMapper($converter, 'default', 'wf-1');
        $info = $mapper->fromMessage(new PendingActivityInfo([
            'activity_type' => new ActivityType(['name' => 'MyActivity']),
            'activity_options' => (new ActivityOptionsMessage())
                ->setTaskQueue((new TaskQueueMessage())->setName('my-tq')),
            'heartbeat_details' => $signed->toPayloads(),
        ]));

        \Testo\Assert::same($info->heartbeatDetails->getValue(0, Type::TYPE_STRING), 'hb-progress');
    }

    /**
     * The activity worker encodes heartbeat details with the full activity context, which
     * includes the workflow type; describe() must decode them under the very same context.
     */
    #[\Testo\Test]
    public function testHeartbeatDetailsDecodeWithWorkflowTypeInActivityContext(): void
    {
        $converter = new DataConverter(new ActivityContextSigningConverter());

        // Exactly what ActivitySerializationContextFactory::fromActivityInfo() builds at runtime.
        $signingConverter = $converter->withSerializationContext(new ActivitySerializationContext(
            namespace: 'default',
            workflowId: 'wf-1',
            workflowType: 'MyWorkflow',
            activityType: 'MyActivity',
            taskQueue: 'my-tq',
        ));
        $signed = EncodedValues::fromValues(['hb-progress'], $signingConverter);

        $mapper = new PendingActivityInfoMapper($converter, 'default', 'wf-1', 'MyWorkflow');
        $info = $mapper->fromMessage(new PendingActivityInfo([
            'activity_type' => new ActivityType(['name' => 'MyActivity']),
            'activity_options' => (new ActivityOptionsMessage())
                ->setTaskQueue((new TaskQueueMessage())->setName('my-tq')),
            'heartbeat_details' => $signed->toPayloads(),
        ]));

        \Testo\Assert::same($info->heartbeatDetails->getValue(0, Type::TYPE_STRING), 'hb-progress');
    }

    /**
     * The last activity failure is converted with the same activity context as the heartbeat
     * details, so its details payloads must decode under the workflow type as well.
     */
    #[\Testo\Test]
    public function testLastFailureDetailsDecodeWithWorkflowTypeInActivityContext(): void
    {
        $converter = new DataConverter(new ActivityContextSigningConverter());

        $context = new ActivitySerializationContext(
            namespace: 'default',
            workflowId: 'wf-1',
            workflowType: 'MyWorkflow',
            activityType: 'MyActivity',
            taskQueue: 'my-tq',
        );
        $signed = EncodedValues::fromValues(['failure-detail'], $converter->withSerializationContext($context));

        $mapper = new PendingActivityInfoMapper($converter, 'default', 'wf-1', 'MyWorkflow');
        $info = $mapper->fromMessage(new PendingActivityInfo([
            'activity_type' => new ActivityType(['name' => 'MyActivity']),
            'activity_options' => (new ActivityOptionsMessage())
                ->setTaskQueue((new TaskQueueMessage())->setName('my-tq')),
            'last_failure' => (new Failure())
                ->setMessage('boom')
                ->setApplicationFailureInfo(
                    (new ApplicationFailureInfo())->setType('MyError')->setDetails($signed->toPayloads()),
                ),
        ]));

        \Testo\Assert::instanceOf($info->lastFailure, ApplicationFailure::class);
        \Testo\Assert::same($info->lastFailure->getDetails()->getValue(0, Type::TYPE_STRING), 'failure-detail');
    }
}

final class ActivityContextSigningConverter implements PayloadConverterInterface, SerializationContextAwareInterface
{
    private const ENCODING = 'act-signed';

    private ?SerializationContext $context = null;

    public function withSerializationContext(?SerializationContext $context): static
    {
        $clone = clone $this;
        $clone->context = $context;
        return $clone;
    }

    public function getSerializationContext(): ?SerializationContext
    {
        return $this->context;
    }

    public function getEncodingType(): string
    {
        return self::ENCODING;
    }

    public function toPayload($value): ?Payload
    {
        if (!\is_string($value)) {
            return null;
        }

        return (new Payload())
            ->setMetadata(['encoding' => self::ENCODING, 'signature' => $this->signature()])
            ->setData($value);
    }

    public function fromPayload(Payload $payload, Type $type): mixed
    {
        $metadata = $payload->getMetadata();
        $actual = $metadata['signature'] ?? '';
        $expected = $this->signature();

        if ($actual !== $expected) {
            throw new \RuntimeException(
                \sprintf('Signature mismatch: expected "%s", got "%s"', $expected, $actual),
            );
        }

        return $payload->getData();
    }

    private function signature(): string
    {
        return $this->context instanceof ActivitySerializationContext
            ? (string) $this->context->workflowId
                . ':' . (string) $this->context->workflowType
                . ':' . (string) $this->context->activityType
                . ':' . (string) $this->context->taskQueue
            : '';
    }
}
