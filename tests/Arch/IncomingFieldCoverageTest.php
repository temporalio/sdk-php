<?php

declare(strict_types=1);

namespace Temporal\Tests\Arch;

use Google\Protobuf\Internal\Message;
use PHPUnit\Framework\TestCase;
use Spiral\Attributes\AttributeReader;
use Temporal\Api\Activity\V1\ActivityExecutionInfo;
use Temporal\Api\Activity\V1\ActivityExecutionListInfo;
use Temporal\Api\Schedule\V1\ScheduleActionResult;
use Temporal\Api\Schedule\V1\ScheduleInfo;
use Temporal\Api\Schedule\V1\ScheduleListInfo;
use Temporal\Api\Workflow\V1\PendingActivityInfo;
use Temporal\Api\Workflow\V1\WorkflowExecutionConfig;
use Temporal\Api\Workflow\V1\WorkflowExecutionInfo;
use Temporal\Client\Schedule\Info;
use Temporal\DataConverter\DataConverter;
use Temporal\Exception\Failure\TemporalFailure;
use Temporal\Internal\Mapper\ActivityExecutionMapper;
use Temporal\Internal\Mapper\PendingActivityInfoMapper;
use Temporal\Internal\Mapper\WorkflowExecutionConfigMapper;
use Temporal\Internal\Mapper\WorkflowExecutionInfoMapper;
use Temporal\Internal\Marshaller\Mapper\AttributeMapperFactory;
use Temporal\Internal\Marshaller\Marshaller;
use Temporal\Internal\Marshaller\ProtoToArrayConverter;

final class IncomingFieldCoverageTest extends TestCase
{
    private const DEPRECATED = 'The protobuf API deprecates this field.';
    private const RAW_RESPONSE = 'The Go and Java SDKs give this field only in the raw response.';
    private const SCHEDULE = 'The Go and Java schedule APIs omit this field.';

    private const IGNORED = [
        WorkflowExecutionInfo::class => [
            'assigned_build_id' => self::DEPRECATED,
            'inherited_build_id' => self::DEPRECATED,
            'versioning_info.deployment.series_name' => self::DEPRECATED,
            'versioning_info.deployment.build_id' => self::DEPRECATED,
            'versioning_info.version' => self::DEPRECATED,
            'versioning_info.versioning_override.behavior' => self::DEPRECATED,
            'versioning_info.versioning_override.deployment.series_name' => self::DEPRECATED,
            'versioning_info.versioning_override.deployment.build_id' => self::DEPRECATED,
            'versioning_info.versioning_override.pinned_version' => self::DEPRECATED,
            'versioning_info.deployment_transition.deployment.series_name' => self::DEPRECATED,
            'versioning_info.deployment_transition.deployment.build_id' => self::DEPRECATED,
            'versioning_info.version_transition.version' => self::DEPRECATED,
            'versioning_info.revision_number' => 'History and Matching use this counter to detect stale task routing.',
            'auto_reset_points.points.build_id' => self::RAW_RESPONSE,
            'external_payload_count' => self::RAW_RESPONSE,
            'external_payload_size_bytes' => self::RAW_RESPONSE,
            'priority.fairness_key' => self::RAW_RESPONSE,
            'priority.fairness_weight' => self::RAW_RESPONSE,
            'priority.priority_key' => self::RAW_RESPONSE,
            'versioning_info.behavior' => self::RAW_RESPONSE,
            'versioning_info.continue_as_new_initial_versioning_behavior' => self::RAW_RESPONSE,
            'versioning_info.deployment_version.build_id' => self::RAW_RESPONSE,
            'versioning_info.deployment_version.deployment_name' => self::RAW_RESPONSE,
            'versioning_info.version_transition.deployment_version.build_id' => self::RAW_RESPONSE,
            'versioning_info.version_transition.deployment_version.deployment_name' => self::RAW_RESPONSE,
            'versioning_info.versioning_override.auto_upgrade' => self::RAW_RESPONSE,
            'versioning_info.versioning_override.one_time.target_deployment_version.build_id' => self::RAW_RESPONSE,
            'versioning_info.versioning_override.one_time.target_deployment_version.deployment_name' => self::RAW_RESPONSE,
            'versioning_info.versioning_override.pinned.behavior' => self::RAW_RESPONSE,
            'versioning_info.versioning_override.pinned.version.build_id' => self::RAW_RESPONSE,
            'versioning_info.versioning_override.pinned.version.deployment_name' => self::RAW_RESPONSE,
            'worker_deployment_name' => self::RAW_RESPONSE,
        ],
        WorkflowExecutionConfig::class => [
            'task_queue.kind' => self::RAW_RESPONSE,
            'task_queue.normal_name' => self::RAW_RESPONSE,
        ],
        PendingActivityInfo::class => [
            'use_workflow_build_id' => self::DEPRECATED,
            'last_independently_assigned_build_id' => self::DEPRECATED,
            'last_worker_version_stamp.build_id' => self::DEPRECATED,
            'last_worker_version_stamp.use_versioning' => self::DEPRECATED,
            'last_deployment.series_name' => self::DEPRECATED,
            'last_deployment.build_id' => self::DEPRECATED,
            'last_worker_deployment_version' => self::DEPRECATED,
            'activity_options.priority.fairness_key' => self::RAW_RESPONSE,
            'activity_options.priority.fairness_weight' => self::RAW_RESPONSE,
            'activity_options.priority.priority_key' => self::RAW_RESPONSE,
            'activity_options.start_delay.nanos' => self::RAW_RESPONSE,
            'activity_options.start_delay.seconds' => self::RAW_RESPONSE,
            'activity_options.task_queue.kind' => self::RAW_RESPONSE,
            'activity_options.task_queue.normal_name' => self::RAW_RESPONSE,
        ],
        ActivityExecutionInfo::class => [
            'closed_by_principal.name_at_write_time' => self::RAW_RESPONSE,
            'closed_by_principal.type' => self::RAW_RESPONSE,
            'eager_execution_accepted' => self::RAW_RESPONSE,
            'header.fields.data' => self::RAW_RESPONSE,
            'header.fields.external_payloads.size_bytes' => self::RAW_RESPONSE,
            'header.fields.metadata' => self::RAW_RESPONSE,
            'last_worker_principal.name_at_write_time' => self::RAW_RESPONSE,
            'last_worker_principal.type' => self::RAW_RESPONSE,
            'links.activity.activity_id' => self::RAW_RESPONSE,
            'links.activity.namespace' => self::RAW_RESPONSE,
            'links.activity.run_id' => self::RAW_RESPONSE,
            'links.batch_job.job_id' => self::RAW_RESPONSE,
            'links.callback.component_path' => self::RAW_RESPONSE,
            'links.callback.execution.business_id' => self::RAW_RESPONSE,
            'links.callback.execution.run_id' => self::RAW_RESPONSE,
            'links.callback.execution.type' => self::RAW_RESPONSE,
            'links.callback.namespace' => self::RAW_RESPONSE,
            'links.callback.request_id' => self::RAW_RESPONSE,
            'links.nexus_operation.namespace' => self::RAW_RESPONSE,
            'links.nexus_operation.operation_id' => self::RAW_RESPONSE,
            'links.nexus_operation.run_id' => self::RAW_RESPONSE,
            'links.workflow.namespace' => self::RAW_RESPONSE,
            'links.workflow.reason' => self::RAW_RESPONSE,
            'links.workflow.run_id' => self::RAW_RESPONSE,
            'links.workflow.workflow_id' => self::RAW_RESPONSE,
            'links.workflow_event.event_ref.event_id' => self::RAW_RESPONSE,
            'links.workflow_event.event_ref.event_type' => self::RAW_RESPONSE,
            'links.workflow_event.namespace' => self::RAW_RESPONSE,
            'links.workflow_event.request_id_ref.event_type' => self::RAW_RESPONSE,
            'links.workflow_event.request_id_ref.request_id' => self::RAW_RESPONSE,
            'links.workflow_event.run_id' => self::RAW_RESPONSE,
            'links.workflow_event.workflow_id' => self::RAW_RESPONSE,
            'propagated_nexus_serialization_context.endpoint' => self::RAW_RESPONSE,
            'propagated_nexus_serialization_context.operation' => self::RAW_RESPONSE,
            'propagated_nexus_serialization_context.service' => self::RAW_RESPONSE,
            'sdk_name' => self::RAW_RESPONSE,
            'sdk_version' => self::RAW_RESPONSE,
            'started_by_principal.name_at_write_time' => self::RAW_RESPONSE,
            'started_by_principal.type' => self::RAW_RESPONSE,
            'state_size_bytes' => self::RAW_RESPONSE,
            'state_transition_count' => self::RAW_RESPONSE,
        ],
        ActivityExecutionListInfo::class => [
            'state_size_bytes' => self::RAW_RESPONSE,
            'state_transition_count' => self::RAW_RESPONSE,
        ],
        ScheduleInfo::class => [
            'invalid_schedule_error' => self::DEPRECATED,
            'buffer_dropped' => self::SCHEDULE,
            'buffer_size' => self::SCHEDULE,
            'recent_actions.start_workflow_status' => self::SCHEDULE,
            'state_size_bytes' => self::SCHEDULE,
            'time_skipping_info.current_time.seconds' => self::SCHEDULE,
            'time_skipping_info.current_time.nanos' => self::SCHEDULE,
            'time_skipping_info.effective_config.enabled' => self::SCHEDULE,
            'time_skipping_info.effective_config.fast_forward_config.id' => self::SCHEDULE,
            'time_skipping_info.effective_config.fast_forward_config.duration.seconds' => self::SCHEDULE,
            'time_skipping_info.effective_config.fast_forward_config.duration.nanos' => self::SCHEDULE,
            'time_skipping_info.effective_config.fast_forward_config.enable_fast_forward_propagation' => self::SCHEDULE,
            'time_skipping_info.effective_config.disable_propagation' => self::SCHEDULE,
            'time_skipping_info.effective_config.max_session_skip_count' => self::SCHEDULE,
            'time_skipping_info.fast_forward_info.fast_forward_duration.seconds' => self::SCHEDULE,
            'time_skipping_info.fast_forward_info.fast_forward_duration.nanos' => self::SCHEDULE,
            'time_skipping_info.fast_forward_info.fast_forward_id' => self::SCHEDULE,
            'time_skipping_info.fast_forward_info.target_time.seconds' => self::SCHEDULE,
            'time_skipping_info.fast_forward_info.target_time.nanos' => self::SCHEDULE,
            'time_skipping_info.fast_forward_info.has_completed' => self::SCHEDULE,
            'time_skipping_info.current_session_skip_count' => self::SCHEDULE,
        ],
        ScheduleListInfo::class => [
            'recent_actions.start_workflow_status' => self::SCHEDULE,
            'state_size_bytes' => self::SCHEDULE,
        ],
        ScheduleActionResult::class => [
            'start_workflow_status' => self::SCHEDULE,
        ],
    ];

    public function testIncomingFields(): void
    {
        $converter = DataConverter::createDefault();
        $activity = new ActivityExecutionMapper($converter, 'default');
        $proto = new ProtoToArrayConverter($converter);
        $marshaller = new Marshaller(new AttributeMapperFactory(new AttributeReader()));
        $schedule = static fn(string $class) => static fn(Message $message) => $marshaller->unmarshal(
            $proto->convert($message),
            (new \ReflectionClass($class))->newInstanceWithoutConstructor(),
        );

        $mappers = [
            WorkflowExecutionInfo::class => (new WorkflowExecutionInfoMapper($converter))->fromMessage(...),
            WorkflowExecutionConfig::class => (new WorkflowExecutionConfigMapper($converter))->fromMessage(...),
            PendingActivityInfo::class => (new PendingActivityInfoMapper($converter, 'default'))->fromMessage(...),
            ActivityExecutionInfo::class => $activity->fromInfo(...),
            ActivityExecutionListInfo::class => $activity->fromListInfo(...),
            ScheduleInfo::class => $schedule(Info\ScheduleInfo::class),
            ScheduleListInfo::class => $schedule(Info\ScheduleListInfo::class),
            ScheduleActionResult::class => $schedule(Info\ScheduleActionResult::class),
        ];

        $errors = [];
        foreach ($mappers as $class => $map) {
            $ignored = $this->ignoredFields($class, $map);
            $allowed = self::IGNORED[$class] ?? [];
            $errors[] = ProtoFixture::report($class, $ignored, $allowed);
        }

        $errors = \array_filter($errors);
        self::assertSame(0, \count($errors), \implode("\n\n", $errors));
    }

    private function ignoredFields(string $class, \Closure $map): array
    {
        $ignored = [];
        $seen = [];
        foreach (ProtoFixture::generate(new $class()) as $variant => $fixture) {
            $message = $fixture->message();
            try {
                $dto = $map($message);
            } catch (\InvalidArgumentException $error) {
                if ($variant === '') {
                    throw $error;
                }
                $ignored[$variant] = true;
                continue;
            }

            $before = self::snapshot($dto);
            foreach ($fixture->withoutLeaves() as $path => $cleared) {
                if (isset($seen[$path])) {
                    continue;
                }
                $seen[$path] = true;
                $input = $cleared->message();
                try {
                    $dto = $map($input);
                } catch (\Throwable) {
                    continue;
                }
                if ($before === self::snapshot($dto)) {
                    $ignored[$path] = true;
                }
            }
        }

        return $ignored;
    }

    private static function snapshot(mixed $value): mixed
    {
        return match (true) {
            $value instanceof TemporalFailure => $value->getFailure()?->serializeToString(),
            $value instanceof Message => $value->serializeToString(),
            $value instanceof DataConverter, $value instanceof \UnitEnum => $value,
            \is_object($value) => [$value::class, self::snapshot((array) $value)],
            \is_array($value) => \array_map(self::snapshot(...), $value),
            default => $value,
        };
    }
}
