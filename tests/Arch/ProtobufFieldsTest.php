<?php

declare(strict_types=1);

namespace Temporal\Tests\Arch;

use Google\Protobuf\DescriptorPool;
use Google\Protobuf\FieldDescriptor;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Temporal\Api\Activity\V1\ActivityExecutionInfo as ActivityExecutionInfoMessage;
use Temporal\Api\Activity\V1\ActivityExecutionListInfo;
use Temporal\Api\Activity\V1\ActivityOptions as ActivityOptionsMessage;
use Temporal\Api\Common\V1\Priority as PriorityMessage;
use Temporal\Api\Schedule\V1;
use Temporal\Api\Workflow\V1\NewWorkflowExecutionInfo;
use Temporal\Api\Workflow\V1\PendingActivityInfo as PendingActivityInfoMessage;
use Temporal\Api\Workflow\V1\ResetPointInfo as ResetPointInfoMessage;
use Temporal\Api\Workflow\V1\VersioningOverride as VersioningOverrideMessage;
use Temporal\Api\Workflow\V1\WorkflowExecutionConfig as WorkflowExecutionConfigMessage;
use Temporal\Api\Workflow\V1\WorkflowExecutionInfo as WorkflowExecutionInfoMessage;
use Temporal\Client\Activity\ActivityExecutionDescription;
use Temporal\Client\Activity\ActivityExecutionInfo;
use Temporal\Client\Schedule\Action\StartWorkflowAction;
use Temporal\Client\Schedule\Info;
use Temporal\Client\Schedule\Policy\SchedulePolicies;
use Temporal\Client\Schedule\Schedule;
use Temporal\Client\Schedule\Spec;
use Temporal\Common\Priority;
use Temporal\Common\Versioning\VersioningOverride;
use Temporal\Internal\Marshaller\Meta\Marshal;
use Temporal\Workflow\PendingActivityInfo;
use Temporal\Workflow\PendingActivityOptions;
use Temporal\Workflow\ResetPointInfo;
use Temporal\Workflow\WorkflowExecutionConfig;
use Temporal\Workflow\WorkflowExecutionInfo;

final class ProtobufFieldsTest extends TestCase
{
    public static function messages(): iterable
    {
        yield [V1\Schedule::class, [Schedule::class]];
        yield [V1\ScheduleSpec::class, [Spec\ScheduleSpec::class]];
        yield [V1\StructuredCalendarSpec::class, [Spec\StructuredCalendarSpec::class]];
        yield [V1\CalendarSpec::class, [Spec\CalendarSpec::class]];
        yield [V1\IntervalSpec::class, [Spec\IntervalSpec::class]];
        yield [V1\Range::class, [Spec\Range::class]];
        yield [V1\ScheduleState::class, [Spec\ScheduleState::class]];
        yield [V1\SchedulePolicies::class, [SchedulePolicies::class], ['keep_original_workflow_id']];
        yield [NewWorkflowExecutionInfo::class, [StartWorkflowAction::class], ['cron_schedule']];
        yield [PriorityMessage::class, [Priority::class]];
        yield [V1\ScheduleInfo::class, [Info\ScheduleInfo::class], [
            'buffer_dropped',
            'buffer_size',
            'invalid_schedule_error',
            'state_size_bytes',
            'time_skipping_info',
        ]];
        yield [V1\ScheduleListInfo::class, [Info\ScheduleListInfo::class], ['state_size_bytes']];
        yield [V1\ScheduleActionResult::class, [Info\ScheduleActionResult::class], ['start_workflow_status']];
        yield [WorkflowExecutionInfoMessage::class, [WorkflowExecutionInfo::class], [
            'assigned_build_id',
            'external_payload_count',
            'external_payload_size_bytes',
            'inherited_build_id',
            'priority',
            'versioning_info',
            'worker_deployment_name',
        ]];
        yield [WorkflowExecutionConfigMessage::class, [WorkflowExecutionConfig::class]];
        yield [ResetPointInfoMessage::class, [ResetPointInfo::class], ['build_id']];
        yield [PendingActivityInfoMessage::class, [PendingActivityInfo::class], [
            'last_deployment',
            'last_independently_assigned_build_id',
            'last_worker_deployment_version',
            'last_worker_version_stamp',
            'use_workflow_build_id',
        ]];
        yield [ActivityOptionsMessage::class, [PendingActivityOptions::class], ['priority', 'start_delay']];
        yield [ActivityExecutionInfoMessage::class, [ActivityExecutionDescription::class, ActivityExecutionInfo::class], [
            'closed_by_principal',
            'eager_execution_accepted',
            'header',
            'last_worker_principal',
            'links',
            'propagated_nexus_serialization_context',
            'sdk_name',
            'sdk_version',
            'started_by_principal',
            'state_size_bytes',
            'state_transition_count',
        ]];
        yield [ActivityExecutionListInfo::class, [ActivityExecutionInfo::class], [
            'state_size_bytes',
            'state_transition_count',
        ]];
    }

    #[DataProvider('messages')]
    public function testDtoHasAllProtobufFields(string $message, array $dtos, array $unsupported = []): void
    {
        $fields = \array_map(static fn(FieldDescriptor $field) => $field->getName(), self::fields($message));
        $missing = \array_diff($fields, ...\array_map(self::dtoFields(...), $dtos));
        \sort($missing);

        self::assertSame($unsupported, $missing, \implode(', ', $dtos) . " does not have all the fields of $message.");
    }

    public function testVersioningOverrideHasAllProtobufVariants(): void
    {
        $missing = [];
        foreach (self::fields(VersioningOverrideMessage::class) as $field) {
            $factory = \lcfirst(\str_replace('_', '', \ucwords($field->getName(), '_')));
            if ($field->getContainingOneof() !== null && !\method_exists(VersioningOverride::class, $factory)) {
                $missing[] = $field->getName();
            }
        }

        self::assertSame([], $missing, VersioningOverride::class . ' does not have all the protobuf variants.');
    }

    private static function fields(string $message): array
    {
        $_ = new $message();
        $descriptor = DescriptorPool::getGeneratedPool()->getDescriptorByClassName($message);

        return \array_map($descriptor->getField(...), \range(0, $descriptor->getFieldCount() - 1));
    }

    private static function dtoFields(string $dto): array
    {
        $names = [];
        foreach ((new \ReflectionClass($dto))->getProperties() as $property) {
            $attributes = $property->getAttributes(Marshal::class, \ReflectionAttribute::IS_INSTANCEOF);
            foreach ($attributes as $attribute) {
                $names[] = $attribute->newInstance()->name ?? $property->getName();
            }
            if ($attributes === []) {
                $names[] = \strtolower(\preg_replace('/[A-Z]/', '_$0', $property->getName()));
            }
        }

        return $names;
    }
}
