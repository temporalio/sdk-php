<?php

declare(strict_types=1);

use RoadRunner\Temporal\DTO\V1\Frame;
use RoadRunner\Temporal\DTO\V1\Message;
use Temporal\Api\Common\V1\Payloads;
use Temporal\DataConverter\DataConverterInterface;
use Temporal\DataConverter\EncodedValues;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Exception\Failure\ChildWorkflowFailure;
use Temporal\Exception\Failure\FailureConverter;
use Temporal\Exception\Failure\TemporalFailure;
use Temporal\Workflow\ParentClosePolicy;

final class FrameReader
{
    private const NEXUS_CANCELLATIONS = ['WaitCompleted', 'Abandon', 'TryCancel', 'WaitRequested', 'WaitCompleted'];

    private const GENERATED_WORKFLOW_ID = '/^run_\d+$/D';

    public function __construct(
        private readonly DataConverterInterface $converter,
    ) {}

    public function commands(string $frame): array
    {
        return \array_map($this->command(...), $this->messages($frame));
    }

    public function answer(string $frame): ?array
    {
        foreach ($this->messages($frame) as $message) {
            if ($message->getCommand() === '') {
                return $message->hasFailure() ? null : ['result' => $this->values($message)[0] ?? null];
            }
        }

        return null;
    }

    public function events(string $frame): array
    {
        return \array_values(\array_filter(\array_map($this->event(...), $this->messages($frame))));
    }

    private function messages(string $frame): array
    {
        $decoded = new Frame();
        $decoded->mergeFromString($frame);

        return \iterator_to_array($decoded->getMessages());
    }

    private function event(Message $message): ?array
    {
        $id = (int) $message->getId();
        $options = \json_decode($message->getOptions() ?: '{}', true, flags: \JSON_THROW_ON_ERROR);

        return match ($message->getCommand()) {
            'StartWorkflow' => ['event' => 'start'],
            'CancelWorkflow' => ['event' => 'cancel'],
            'InvokeSignal' => ['event' => 'signal', 'message' => [$options['name'] => $this->values($message)]],
            'InvokeUpdate' => [
                'event' => 'update',
                'message' => [$options['name'] => $this->values($message)],
                'update' => $options['updateId'],
            ],
            '' => ['event' => 'reply', 'id' => $id] + ($message->hasFailure()
                ? ['ok' => false, 'error' => [$id => $this->messageFailure($message)]]
                : ['ok' => true, 'value' => [$id => $this->values($message)[0] ?? null]]),
            default => null,
        };
    }

    private function values(Message $message): array
    {
        $values = [];
        foreach ($message->hasPayloads() ? $message->getPayloads()->getPayloads() : [] as $payload) {
            $metadata = $payload->getMetadata();
            $values[] = match (isset($metadata['encoding']) ? $metadata['encoding'] : null) {
                'binary/plain' => $payload->getData(),
                'json/protobuf' => \json_decode($payload->getData(), true, flags: \JSON_THROW_ON_ERROR),
                'binary/protobuf' => \base64_encode($payload->getData()),
                default => EncodedValues::fromPayloads(new Payloads(['payloads' => [$payload]]), $this->converter)->getValue(0),
            };
        }

        return $values;
    }

    private function messageFailure(Message $message): array
    {
        return $this->failure(FailureConverter::mapFailureToException($message->getFailure(), $this->converter));
    }

    private function command(Message $command): array
    {
        $options = \json_decode($command->getOptions() ?: '{}', true, flags: \JSON_THROW_ON_ERROR);
        $values = $this->values($command);
        $failure = $command->hasFailure() ? $this->messageFailure($command) : null;
        $outcome = $failure === null ? ['result' => $values[0] ?? null] : ['failure' => $failure];
        $name = $command->getCommand() ?: 'Ack';
        $id = (int) $command->getId() === 0 ? [] : ['id' => (int) $command->getId()];

        return ['command' => $name, ...$id, ...match ($name) {
            'ExecuteActivity' => [
                'name' => $options['name'],
                'args' => $values,
                'wait' => $options['options']['WaitForCancellation'] ?? false,
                'attempts' => $options['options']['RetryPolicy']['maximum_attempts'] ?? 0,
                ...self::identity('activityId', $options['options']['ActivityID'] ?? ''),
            ],
            'ExecuteLocalActivity' => ['name' => $options['name'], 'args' => $values, 'wait' => false],
            'ExecuteChildWorkflow' => [
                'name' => $options['name'],
                'args' => $values,
                'wait' => $options['options']['WaitForCancellation'] ?? false,
                ...self::identity('workflowId', \preg_replace(self::GENERATED_WORKFLOW_ID, '', $options['options']['WorkflowID'] ?? '')),
                ...($options['options']['ParentClosePolicy'] ?? null) === ParentClosePolicy::POLICY_ABANDON ? ['abandoned' => true] : [],
            ],
            'ExecuteNexusOperation' => [
                'name' => $options['operation'],
                'args' => $values,
                'service' => $options['service'],
                'cancellation' => self::NEXUS_CANCELLATIONS[$options['options']['cancellationType'] ?? 0],
            ],
            'GetNexusOperationStarted' => ['start' => $options['id']],
            'ContinueAsNew' => ['name' => $options['name'], 'args' => $values],
            'SignalExternalWorkflow' => ['name' => $options['signal'], 'args' => $values, 'workflow' => $options['workflowID']],
            'CancelExternalWorkflow' => ['workflow' => $options['workflowID']],
            'GetChildWorkflowExecution' => ['child' => $options['id']],
            'NewTimer' => ['seconds' => \intdiv($options['ms'], 1000), 'milliseconds' => $options['ms'] % 1000],
            'SideEffect' => ['value' => $values[0]],
            'Cancel' => ['ids' => $options['ids']],
            'UpsertWorkflowSearchAttributes' => ['searchAttributes' => $options['searchAttributes']],
            'UpsertWorkflowTypedSearchAttributes' => ['searchAttributes' => $options['search_attributes']],
            'UpsertMemo' => ['memo' => $options['memo']],
            'CompleteWorkflow', 'Panic' => $outcome,
            'UpdateCompleted' => ['update' => $options['id'], ...$outcome],
            'UpdateValidated' => ['update' => $options['id'], ...($failure === null ? [] : $outcome)],
            default => [],
        }];
    }

    private static function identity(string $field, string $id): array
    {
        return $id === '' ? [] : [$field => $id];
    }

    private static function className(\ReflectionClass $class): string
    {
        if (!$class->isAnonymous()) {
            return $class->getShortName();
        }
        $file = \substr($class->getFileName(), \strlen(\realpath($GLOBALS['argv'][1])) + 1);

        return \sprintf('%s@anonymous %s:%d', $class->getParentClass()->getShortName(), $file, $class->getStartLine());
    }

    private function failure(\Throwable $failure): array
    {
        $type = $failure instanceof ApplicationFailure && \class_exists($failure->getType()) ? $failure->getType() : $failure::class;
        $previous = $failure->getPrevious();

        return [
            'class' => self::className(new \ReflectionClass($type)),
            'message' => match (true) {
                $failure instanceof ActivityFailure, $failure instanceof ChildWorkflowFailure => '',
                $failure instanceof TemporalFailure => \explode("\nStackTrace:\n", $failure->getOriginalMessage())[0],
                default => $failure->getMessage(),
            },
            'previous' => $previous === null ? null : $this->failure($previous),
        ];
    }
}
