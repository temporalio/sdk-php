<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Schedule;

use Google\Protobuf\Descriptor;
use Google\Protobuf\DescriptorPool;
use Google\Protobuf\FieldDescriptor;
use Google\Protobuf\Internal\GPBType;
use Google\Protobuf\Internal\Message;
use Google\Protobuf\PrintOptions;
use PHPUnit\Framework\TestCase;
use Spiral\Attributes\AttributeReader;
use Temporal\Api\Common\V1\Payload;
use Temporal\Api\Schedule\V1\Schedule;
use Temporal\Api\Sdk\V1\UserMetadata;
use Temporal\Api\Workflowservice\V1\DescribeScheduleResponse;
use Temporal\Api\Workflowservice\V1\UpdateScheduleRequest;
use Temporal\Api\Workflowservice\V1\UpdateScheduleResponse;
use Temporal\Client\ClientOptions;
use Temporal\Client\GRPC\ServiceClientInterface;
use Temporal\Client\Schedule\ScheduleHandle;
use Temporal\Client\Schedule\Update\ScheduleUpdate;
use Temporal\Client\Schedule\Update\ScheduleUpdateInput;
use Temporal\DataConverter\DataConverter;
use Temporal\Internal\Marshaller\Mapper\AttributeMapperFactory;
use Temporal\Internal\Marshaller\Marshaller;
use Temporal\Internal\Marshaller\ProtoToArrayConverter;

final class ScheduleFieldCoverageTestCase extends TestCase
{
    private const DROPPED = [
        'action.start_workflow.cron_schedule' => 'ScheduleAction prohibits cron schedules.',
        'action.start_workflow.task_queue.kind' => 'The SDK stores only the task queue name.',
        'action.start_workflow.task_queue.normal_name' => 'The SDK stores only the task queue name.',
        'action.start_workflow.versioning_override.behavior' => 'VersioningOverride deprecates behavior.',
        'action.start_workflow.versioning_override.deployment.build_id' => 'VersioningOverride deprecates deployment.',
        'action.start_workflow.versioning_override.deployment.series_name' => 'VersioningOverride deprecates deployment.',
        'action.start_workflow.versioning_override.pinned_version' => 'VersioningOverride deprecates pinned_version.',
        'policies.keep_original_workflow_id' => 'The Go and Java SDKs omit this field.',
    ];

    public function testScheduleUpdatePreservesFields(): void
    {
        new Schedule();
        $descriptor = DescriptorPool::getGeneratedPool()->getDescriptorByClassName(Schedule::class);
        $changes = [];
        foreach ($this->messages($descriptor) as $schedule) {
            $before = $this->fields($schedule);
            $after = $this->fields($this->update($schedule));
            foreach (\array_keys($before + $after) as $path) {
                if (($before[$path] ?? null) !== ($after[$path] ?? null)) {
                    $changes[$path] = true;
                }
            }
        }

        self::assertSame([], \array_filter([
            'Unexpected changes' => \array_keys(\array_diff_key($changes, self::DROPPED)),
            'Unused exceptions' => \array_keys(\array_diff_key(self::DROPPED, $changes)),
        ]));
    }

    private function update(Schedule $schedule): Schedule
    {
        $client = $this->createStub(ServiceClientInterface::class);
        $client->method('DescribeSchedule')->willReturn((new DescribeScheduleResponse())->setSchedule($schedule));
        $client->method('UpdateSchedule')->willReturnCallback(
            static function (UpdateScheduleRequest $request) use (&$result): UpdateScheduleResponse {
                $result = $request->getSchedule();

                return new UpdateScheduleResponse();
            },
        );

        $converter = DataConverter::createDefault();
        $handle = new ScheduleHandle(
            $client,
            new ClientOptions(),
            $converter,
            new Marshaller(new AttributeMapperFactory(new AttributeReader())),
            new ProtoToArrayConverter($converter),
            'default',
            'test',
        );
        $handle->update(static fn(ScheduleUpdateInput $input) => ScheduleUpdate::new($input->description->schedule));

        return $result;
    }

    private function messages(Descriptor $descriptor): iterable
    {
        $class = $descriptor->getClass();
        $groups = [];
        for ($i = 0; $i < $descriptor->getFieldCount(); ++$i) {
            $field = $descriptor->getField($i);
            $group = $field->getContainingOneof()?->getName() ?? $i;
            foreach ($this->values($class, $field) as $value) {
                $groups[$group][] = [$field->getName() => $value];
            }
        }

        $rows = [[]];
        foreach ($groups as $choices) {
            $next = [];
            foreach ($rows as $row) {
                foreach ($choices as $choice) {
                    $next[] = $row + $choice;
                }
            }
            $rows = $next;
        }

        foreach ($rows as $row) {
            yield new $class($row);
        }
    }

    private function values(string $parent, FieldDescriptor $field): iterable
    {
        if ($field->isMap()) {
            $entry = $field->getMessageType();
            $key = $entry->getField(0)->getType() === GPBType::STRING ? 'key' : 1;
            foreach ($this->values($entry->getClass(), $entry->getField(1)) as $value) {
                yield [$key => $value];
            }
            return;
        }

        $values = match ($field->getType()) {
            GPBType::MESSAGE => $parent === UserMetadata::class && $field->getMessageType()->getClass() === Payload::class
                ? [DataConverter::createDefault()->toPayload($field->getName())]
                : $this->messages($field->getMessageType()),
            GPBType::ENUM => [$field->getEnumType()->getValue($field->getEnumType()->getValueCount() - 1)->getNumber()],
            GPBType::STRING, GPBType::BYTES => [$field->getName()],
            GPBType::BOOL => [true],
            default => [$field->getName() === 'nanos' ? 500_000_000 : 1],
        };

        foreach ($values as $value) {
            yield $field->isRepeated() ? [$value] : $value;
        }
    }

    private function fields(Message $message): array
    {
        $json = $message->serializeToJsonString(PrintOptions::PRESERVE_PROTO_FIELD_NAMES);
        return $this->flatten(\json_decode($json, true, flags: JSON_THROW_ON_ERROR));
    }

    private function flatten(array $fields, string $prefix = ''): array
    {
        $result = [];
        foreach ($fields as $key => $value) {
            $path = $prefix . $key;
            if (\is_array($value) && $value !== []) {
                $result += $this->flatten($value, $path . '.');
            } else {
                $result[$path] = $value;
            }
        }
        return $result;
    }
}
