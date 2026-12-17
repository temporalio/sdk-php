<?php

declare(strict_types=1);

namespace Temporal\Tests\Arch;

use Google\Protobuf\DescriptorPool;
use Google\Protobuf\FieldDescriptor;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Temporal\Api\Common\V1\Priority as PriorityMessage;
use Temporal\Api\Schedule\V1;
use Temporal\Api\Workflow\V1\NewWorkflowExecutionInfo;
use Temporal\Api\Workflow\V1\VersioningOverride as VersioningOverrideMessage;
use Temporal\Client\Schedule\Action\StartWorkflowAction;
use Temporal\Client\Schedule\Policy\SchedulePolicies;
use Temporal\Client\Schedule\Schedule;
use Temporal\Client\Schedule\Spec;
use Temporal\Common\Priority;
use Temporal\Common\Versioning\VersioningOverride;
use Temporal\Internal\Marshaller\Meta\Marshal;

final class ProtobufFieldsTest extends TestCase
{
    public static function scheduleMessages(): iterable
    {
        yield [V1\Schedule::class, Schedule::class];
        yield [V1\ScheduleSpec::class, Spec\ScheduleSpec::class];
        yield [V1\StructuredCalendarSpec::class, Spec\StructuredCalendarSpec::class];
        yield [V1\CalendarSpec::class, Spec\CalendarSpec::class];
        yield [V1\IntervalSpec::class, Spec\IntervalSpec::class];
        yield [V1\Range::class, Spec\Range::class];
        yield [V1\ScheduleState::class, Spec\ScheduleState::class];
        yield [V1\SchedulePolicies::class, SchedulePolicies::class, ['keep_original_workflow_id']];
        yield [NewWorkflowExecutionInfo::class, StartWorkflowAction::class, ['cron_schedule']];
        yield [PriorityMessage::class, Priority::class];
    }

    #[DataProvider('scheduleMessages')]
    public function testDtoHasAllProtobufFields(string $message, string $dto, array $unsupported = []): void
    {
        $fields = \array_map(static fn(FieldDescriptor $field) => $field->getName(), self::fields($message));

        self::assertSame(
            [],
            \array_values(\array_diff($fields, self::marshalNames($dto), $unsupported)),
            "$dto does not have all the fields of $message.",
        );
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
        new $message();
        $descriptor = DescriptorPool::getGeneratedPool()->getDescriptorByClassName($message);

        return \array_map($descriptor->getField(...), \range(0, $descriptor->getFieldCount() - 1));
    }

    private static function marshalNames(string $dto): array
    {
        $names = [];
        foreach ((new \ReflectionClass($dto))->getProperties() as $property) {
            foreach ($property->getAttributes(Marshal::class, \ReflectionAttribute::IS_INSTANCEOF) as $attribute) {
                $names[] = $attribute->newInstance()->name ?? $property->getName();
            }
        }

        return $names;
    }
}
