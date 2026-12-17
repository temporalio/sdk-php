<?php

declare(strict_types=1);

namespace Temporal\Tests\Arch;

use Google\Protobuf\DescriptorPool;
use Google\Protobuf\FieldDescriptor;
use Google\Protobuf\Internal\Message;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Temporal\Api\Workflow\V1\VersioningOverride as VersioningOverrideMessage;
use Temporal\Client\Activity\ActivityExecutionDescription;
use Temporal\Client\Activity\ActivityExecutionInfo;
use Temporal\Client\Common\ServerCapabilities;
use Temporal\Client\Schedule\Action\ScheduleAction;
use Temporal\Client\Schedule\Action\StartWorkflowAction;
use Temporal\Client\Schedule\Info\ScheduleActionResult;
use Temporal\Client\Schedule\Info\ScheduleInfo;
use Temporal\Client\Schedule\Info\ScheduleListInfo;
use Temporal\Client\Schedule\Policy\SchedulePolicies;
use Temporal\Client\Workflow\WorkflowExecutionDescription;
use Temporal\Common\TaskQueue\TaskQueue;
use Temporal\Common\Versioning\VersioningOverride;
use Temporal\Internal\Marshaller\Meta\Marshal;
use Temporal\Workflow\PendingActivityInfo;
use Temporal\Workflow\PendingActivityOptions;
use Temporal\Workflow\ResetPointInfo;
use Temporal\Workflow\WorkflowExecutionInfo;

final class ProtobufFieldsTest extends TestCase
{
    private const NOT_IN_DTO = [
        ActivityExecutionDescription::class => [
            'activity_id',
            'activity_type',
            'close_time',
            'closed_by_principal',
            'eager_execution_accepted',
            'execution_duration',
            'execution_time',
            'header',
            'last_worker_principal',
            'links',
            'propagated_nexus_serialization_context',
            'run_id',
            'schedule_time',
            'sdk_name',
            'sdk_version',
            'search_attributes',
            'started_by_principal',
            'state_size_bytes',
            'state_transition_count',
            'status',
            'task_queue',
        ],
        ActivityExecutionInfo::class => ['state_size_bytes', 'state_transition_count'],
        PendingActivityInfo::class => [
            'last_deployment',
            'last_independently_assigned_build_id',
            'last_worker_deployment_version',
            'last_worker_version_stamp',
            'use_workflow_build_id',
        ],
        PendingActivityOptions::class => ['priority', 'start_delay'],
        ResetPointInfo::class => ['build_id'],
        ScheduleAction::class => ['start_workflow'],
        ScheduleActionResult::class => ['start_workflow_status'],
        ScheduleInfo::class => [
            'buffer_dropped',
            'buffer_size',
            'invalid_schedule_error',
            'state_size_bytes',
            'time_skipping_info',
        ],
        ScheduleListInfo::class => ['state_size_bytes'],
        SchedulePolicies::class => ['keep_original_workflow_id'],
        ServerCapabilities::class => ['server_scaled_deployments', 'server_scaled_provider_cloud_run'],
        StartWorkflowAction::class => ['cron_schedule'],
        TaskQueue::class => ['kind', 'normal_name'],
        WorkflowExecutionDescription::class => [
            'callbacks',
            'execution_config',
            'pending_children',
            'pending_nexus_operations',
            'pending_workflow_task',
            'workflow_execution_info',
            'workflow_extended_info',
        ],
        WorkflowExecutionInfo::class => [
            'assigned_build_id',
            'external_payload_count',
            'external_payload_size_bytes',
            'inherited_build_id',
            'priority',
            'versioning_info',
            'worker_deployment_name',
        ],
    ];

    public static function dtos(): iterable
    {
        $src = \dirname(__DIR__, 2) . '/src/';
        foreach (new \RecursiveIteratorIterator(new \RecursiveDirectoryIterator($src, \FilesystemIterator::SKIP_DOTS)) as $file) {
            if (!\str_contains(\file_get_contents($file->getPathname()), '@see \Temporal\Api\\')) {
                continue;
            }
            $dto = 'Temporal\\' . \strtr(\substr($file->getPathname(), \strlen($src), -4), '/', '\\');
            $doc = (string) (new \ReflectionClass($dto))->getDocComment();
            if (\preg_match('/@see \\\\(Temporal\\\\Api\\\\[\w\\\\]+)/', $doc, $match) && \is_subclass_of($match[1], Message::class)) {
                yield $dto => [$dto, $match[1]];
            }
        }
    }

    #[DataProvider('dtos')]
    public function testDtoHasAllProtobufFields(string $dto, string $message): void
    {
        $fields = \array_map(static fn(FieldDescriptor $field) => $field->getName(), self::fields($message));
        $missing = \array_diff($fields, self::dtoFields($dto));
        \sort($missing);

        self::assertSame(self::NOT_IN_DTO[$dto] ?? [], $missing, "$dto does not have all the fields of $message.");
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
                $names[] = $property->getName();
            }
        }

        return \array_map(self::toSnakeCase(...), $names);
    }

    private static function toSnakeCase(string $name): string
    {
        return \strtolower(\preg_replace('/(?<!^)[A-Z]/', '_$0', $name));
    }
}
