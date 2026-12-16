<?php

declare(strict_types=1);

namespace Temporal\Internal\Marshaller;

use Google\Protobuf\Duration;
use Google\Protobuf\Internal\MapField;
use Google\Protobuf\Internal\Message;
use Google\Protobuf\Internal\OneofField;
use Google\Protobuf\Internal\RepeatedField as InternalRepeatedField;
use Google\Protobuf\RepeatedField;
use Google\Protobuf\Timestamp;
use Temporal\Api\Common\V1\Header;
use Temporal\Api\Common\V1\Memo;
use Temporal\Api\Common\V1\Payload;
use Temporal\Api\Common\V1\Payloads;
use Temporal\Api\Common\V1\SearchAttributes;
use Temporal\Api\Common\V1\WorkflowExecution;
use Temporal\Api\Schedule\V1\Schedule;
use Temporal\Api\Schedule\V1\ScheduleAction;
use Temporal\Api\Schedule\V1\ScheduleActionResult;
use Temporal\Api\Schedule\V1\ScheduleInfo;
use Temporal\Api\Schedule\V1\ScheduleListEntry;
use Temporal\Api\Schedule\V1\ScheduleListInfo;
use Temporal\Api\Schedule\V1\SchedulePolicies;
use Temporal\Api\Schedule\V1\ScheduleSpec;
use Temporal\Api\Schedule\V1\ScheduleState;
use Temporal\Api\Sdk\V1\UserMetadata;
use Temporal\Api\Taskqueue\V1\TaskQueue;
use Temporal\Api\Workflow\V1\NewWorkflowExecutionInfo;
use Temporal\Api\Workflowservice\V1\DescribeScheduleResponse;
use Temporal\DataConverter\DataConverterInterface;
use Temporal\DataConverter\EncodedCollection;
use Temporal\DataConverter\EncodedValues;
use Temporal\DataConverter\ValuesInterface;
use Temporal\Interceptor\HeaderInterface;
use Temporal\Internal\Support\DateInterval;

/**
 * @internal
 */
final class ProtoToArrayConverter
{
    public function __construct(
        private readonly DataConverterInterface $converter,
    ) {}

    public function convert(mixed $message): mixed
    {
        if (!$message instanceof Message) {
            return $message;
        }

        $mapper = $this->getMapper($message);
        return $mapper($message);
    }

    /**
     * @return \Closure(Message): mixed
     */
    private function getMapper(Message $message): \Closure
    {
        $mapper = match ($message::class) {
            Timestamp::class => static fn(Timestamp $input): \DateTimeImmutable =>
                \DateTimeImmutable::createFromMutable($input->toDateTime()),
            Duration::class => static fn(Duration $input): \DateInterval => DateInterval::parse($input),
            SearchAttributes::class => fn(SearchAttributes $input): EncodedCollection =>
                EncodedCollection::fromPayloadCollection(
                    $input->getIndexedFields(),
                    $this->converter,
                ),
            Memo::class => fn(Memo $input): EncodedCollection => EncodedCollection::fromPayloadCollection(
                $input->getFields(),
                $this->converter,
            ),
            Payloads::class => fn(Payloads $input): ValuesInterface =>
                EncodedValues::fromPayloadCollection($input->getPayloads(), $this->converter),
            Header::class => fn(Header $input): HeaderInterface =>
                \Temporal\Interceptor\Header::fromPayloadCollection($input->getFields(), $this->converter),

            ScheduleAction::class => fn(ScheduleAction $scheduleAction): array => [
                'action' => $this->convert(
                    // Use getter for `oneOf` field
                    $scheduleAction->{'get' . \str_replace('_', '', \ucwords($scheduleAction->getAction(), '_'))}(),
                ),
                'start_workflow' => $this->convert($scheduleAction->getStartWorkflow()),
            ],

            DescribeScheduleResponse::class => fn(DescribeScheduleResponse $response): array => [
                'info' => $this->convert($response->getInfo() ?? new ScheduleInfo()),
            ] + $this->toArray($response),

            Schedule::class => fn(Schedule $schedule): array => [
                'spec' => $this->convert($schedule->getSpec() ?? new ScheduleSpec()),
                'policies' => $this->convert($schedule->getPolicies() ?? new SchedulePolicies()),
                'state' => $this->convert($schedule->getState() ?? new ScheduleState()),
            ] + $this->toArray($schedule),

            ScheduleInfo::class => fn(ScheduleInfo $info): array => [
                'create_time' => $this->convert($info->getCreateTime() ?? new Timestamp()),
            ] + $this->toArray($info),

            ScheduleActionResult::class => fn(ScheduleActionResult $result): array => [
                'schedule_time' => $this->convert($result->getScheduleTime() ?? new Timestamp()),
                'actual_time' => $this->convert($result->getActualTime() ?? new Timestamp()),
                'start_workflow_result' => $this->convert($result->getStartWorkflowResult() ?? new WorkflowExecution()),
            ] + $this->toArray($result),

            ScheduleListEntry::class => fn(ScheduleListEntry $entry): array => [
                'info' => $this->convert($entry->getInfo() ?? new ScheduleListInfo()),
            ] + $this->toArray($entry),

            ScheduleListInfo::class => fn(ScheduleListInfo $info): array => [
                'spec' => $this->convert($info->getSpec() ?? new ScheduleSpec()),
            ] + $this->toArray($info),

            NewWorkflowExecutionInfo::class => fn(NewWorkflowExecutionInfo $info): array => [
                'task_queue' => $this->convert($info->getTaskQueue() ?? new TaskQueue()),
                'user_metadata' => $this->convert($info->getUserMetadata() ?? new UserMetadata()),
            ] + $this->toArray($info),

            UserMetadata::class => fn(UserMetadata $metadata) => [
                'summary' => $this->decodeString($metadata->getSummary()),
                'details' => $this->decodeString($metadata->getDetails()),
            ],

            default => null,
        };

        // Return mapper and skip Google Protobuf messages without mapper
        if ($mapper !== null || \str_starts_with($message::class, 'Google\\Protobuf\\')) {
            return $mapper;
        }

        // Default mapper
        return $this->toArray(...);
    }

    private function decodeString(?Payload $payload): string
    {
        return $payload === null ? '' : $this->converter->fromPayload($payload, 'string');
    }

    private function toArray(Message $input): array
    {
        $result = [];
        $reflection = new \ReflectionClass($input::class);
        foreach ($reflection->getProperties() as $property) {
            $name = $property->getName();
            $method = 'get' . \str_replace('_', '', \ucwords($name, '_'));
            if (!\method_exists($input, $method)) {
                continue;
            }
            $value = $input->$method();

            if ($value instanceof Message) {
                $result[$name] = $this->convert($value);
                continue;
            }

            /** @psalm-suppress UndefinedClass, PossibleRawObjectIteration */
            if ($value instanceof RepeatedField
                || $value instanceof InternalRepeatedField
                || $value instanceof MapField
            ) {
                $result[$name] = [];
                foreach ($value as $key => $item) {
                    $result[$name][$key] = $this->convert($item);
                }
                continue;
            }

            if ($value instanceof OneofField) {
                $converted = $this->convert($value->getValue());
                $result[$value->getFieldName()] = $converted;
                $result[$name] = $converted;
                continue;
            }

            $result[$name] = $value;
        }

        return $result;
    }
}
