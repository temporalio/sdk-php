<?php

declare(strict_types=1);

namespace Temporal\Tests\Arch;

use Google\Protobuf\Internal\Message;
use Google\Protobuf\PrintOptions;
use PHPUnit\Framework\TestCase;
use Spiral\Attributes\AttributeReader;
use Temporal\Api\Schedule\V1\Schedule;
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

final class ScheduleFieldCoverageTest extends TestCase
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
        $changes = [];
        foreach (ProtoFixture::generate(new Schedule()) as $fixture) {
            $schedule = $fixture->message();
            $before = $this->fields($schedule);
            $after = $this->fields($this->update($schedule));
            foreach (\array_keys($before + $after) as $path) {
                if (($before[$path] ?? null) !== ($after[$path] ?? null)) {
                    $changes[$path] = true;
                }
            }
        }

        $report = ProtoFixture::report(Schedule::class, $changes, self::DROPPED);
        self::assertSame(true, $report === '', $report);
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
