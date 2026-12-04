<?php

declare(strict_types=1);

namespace Temporal\Tests\Benchmark\Scenario;

use RoadRunner\Temporal\DTO\V1\Frame;
use RoadRunner\Temporal\DTO\V1\Message;
use Temporal\Api\Common\V1\ActivityType;
use Temporal\Api\Common\V1\Header;
use Temporal\Api\Common\V1\Payload;
use Temporal\Api\Common\V1\Payloads;
use Temporal\Api\Enums\V1\RetryState;
use Temporal\Api\Failure\V1\ActivityFailureInfo;
use Temporal\Api\Failure\V1\ApplicationFailureInfo;
use Temporal\Api\Failure\V1\CanceledFailureInfo;
use Temporal\Api\Failure\V1\Failure;
use Temporal\Worker\Transport\CommandBatch;
use Temporal\Worker\Transport\HostConnectionInterface;

final class SimulatedRoadRunner implements HostConnectionInterface
{
    public const TASK_QUEUE = 'default';
    private const RUN_ID = '00000000-0000-4000-8000-000000000001';
    private const WORKFLOW_ID = 'bench-workflow';
    private const FAILING_ACTIVITY = 'BenchActivity.fail';
    private const SILENT_COMMANDS = [
        'UpsertMemo',
        'UpsertWorkflowSearchAttributes',
        'UpsertWorkflowTypedSearchAttributes',
        'UpdateValidated',
        'UpdateCompleted',
    ];

    /** @var list<array{string, string}> */
    public array $batches = [];

    /** @var list<string> */
    public array $outputs = [];

    public ?string $outcome = null;

    /** @var list<Message>|null */
    private ?array $next;

    /** @var list<list<list<mixed>>> */
    private array $rounds;

    /** @var array<int, array{Message, int}> */
    private array $pending = [];

    private bool $isWorkflow;
    private bool $isReplay;
    private int $tick = 0;
    private int $historyLength = 3;
    private int $updates = 0;

    public function __construct(array $scenario)
    {
        $this->isWorkflow = isset($scenario['workflow']);
        $this->isReplay = $scenario['replay'] ?? false;
        $this->rounds = $scenario['inbound'] ?? [];
        $this->next = [$this->isWorkflow ? self::startWorkflow($scenario) : self::invokeActivity($scenario)];
    }

    public function waitBatch(): ?CommandBatch
    {
        if ($this->next === null) {
            return null;
        }
        $messages = $this->next;
        $this->next = null;
        $this->tick++;
        $this->historyLength += 6;
        $tickTime = \gmdate('Y-m-d\TH:i:s', 1_800_000_000 + $this->tick) . '.123456789Z';
        foreach ($messages as $message) {
            $message->setTickTime($tickTime)->setHistoryLength($this->historyLength)->setTaskQueue(self::TASK_QUEUE);
            if ($this->isWorkflow) {
                $message->setRunId(self::RUN_ID);
            }
        }
        $headers = \json_encode([
            'taskQueue' => self::TASK_QUEUE,
            'tickTime' => $tickTime,
            'replay' => $this->isReplay,
            'history_length' => $this->historyLength,
            'history_size' => $this->historyLength * 200,
            'continue_as_new_suggested' => false,
            'rr_id' => 'rr-bench',
        ]);
        $body = (new Frame())->setMessages($messages)->serializeToString();
        $this->batches[] = [$body, $headers];

        return new CommandBatch($body, \json_decode($headers, true));
    }

    public function send(string $frame): void
    {
        $this->outputs[] = $frame;
        if ($this->outcome !== null) {
            return;
        }
        $decoded = new Frame();
        $decoded->mergeFromString($frame);
        if (!$this->isWorkflow) {
            $this->outcome = $decoded->getMessages()[0]->hasFailure() ? 'activity_failed' : 'activity_completed';
            return;
        }
        foreach ($decoded->getMessages() as $message) {
            if ($message->getCommand() === '') {
                continue;
            }
            $this->handleCommand($message);
            if ($this->outcome !== null) {
                $ack = (new Message())->setId($message->getId())->setPayloads(new Payloads());
                $destroy = (new Message())->setCommand('DestroyWorkflow')->setOptions(\json_encode(['runId' => self::RUN_ID]));
                $this->next = [$ack, $destroy];
                return;
            }
        }
        if ($this->rounds !== []) {
            $this->next = \array_map($this->inbound(...), \array_shift($this->rounds));
            return;
        }
        $this->next = $this->resolvePending();
        if ($this->next === []) {
            throw new \RuntimeException('The workflow waits for nothing');
        }
    }

    public function error(\Throwable $error): void
    {
        throw $error;
    }

    private function handleCommand(Message $message): void
    {
        $id = (int) $message->getId();
        $command = $message->getCommand();
        if (\in_array($command, self::SILENT_COMMANDS, true)) {
            return;
        }
        $options = \json_decode($message->getOptions() ?: '{}', true);
        match ($command) {
            'ExecuteActivity' => $this->pending[$id] = [
                ($options['name'] ?? '') === self::FAILING_ACTIVITY
                    ? self::failure($id, self::activityFailure($options['name'], $id))
                    : self::payloads($id, $message->getPayloads()),
                0,
            ],
            'ExecuteLocalActivity', 'SideEffect' => $this->pending[$id] = [self::payloads($id, $message->getPayloads()), 0],
            'NewTimer' => $this->pending[$id] = [(new Message())->setId($id), 0],
            'ExecuteChildWorkflow' => $this->pending[$id] = [self::payloads($id, $message->getPayloads()), 1],
            'GetChildWorkflowExecution' => $this->pending[$id] = [
                self::values($id, ['ID' => 'bench-child', 'RunID' => '00000000-0000-4000-8000-000000000002']),
                0,
            ],
            'GetVersion' => $this->pending[$id] = [self::values($id, 1), 0],
            'Cancel' => $this->cancel($id, $options['ids']),
            'CompleteWorkflow' => $this->outcome = $message->hasFailure() ? 'failed' : 'completed',
            'ContinueAsNew' => $this->outcome = 'continued_as_new',
            default => throw new \RuntimeException("Unexpected command $command"),
        };
    }

    private function cancel(int $id, array $ids): void
    {
        $this->pending[$id] = [self::payloads($id, new Payloads()), 0];
        foreach ($ids as $canceled) {
            if (isset($this->pending[$canceled])) {
                $failure = (new Failure())->setMessage('canceled')->setCanceledFailureInfo(new CanceledFailureInfo());
                $this->pending[$canceled] = [self::failure($canceled, $failure), 0];
            }
        }
    }

    /**
     * @return list<Message>
     */
    private function resolvePending(): array
    {
        $ready = [];
        while ($ready === [] && $this->pending !== []) {
            foreach ($this->pending as $id => [$response, $delay]) {
                if ($delay === 0) {
                    $ready[] = $response;
                    unset($this->pending[$id]);
                    continue;
                }
                $this->pending[$id][1] = $delay - 1;
            }
        }

        return $ready;
    }

    private function inbound(array $request): Message
    {
        [$command, $name] = $request + [null, null];
        $options = ['runId' => self::RUN_ID];
        if ($name !== null) {
            $options['name'] = $name;
        }
        if ($command === 'InvokeUpdate') {
            $options['updateId'] = 'update-' . ++$this->updates;
        }

        return (new Message())
            ->setCommand($command)
            ->setOptions(\json_encode($options))
            ->setPayloads(self::encode(\array_slice($request, 2)))
            ->setHeader(new Header());
    }

    private static function startWorkflow(array $scenario): Message
    {
        $options = ['info' => [
            'WorkflowExecution' => ['ID' => self::WORKFLOW_ID, 'RunID' => self::RUN_ID],
            'WorkflowType' => ['Name' => $scenario['workflow']],
            'TaskQueueName' => self::TASK_QUEUE,
            'WorkflowExecutionTimeout' => 0,
            'WorkflowRunTimeout' => 0,
            'WorkflowTaskTimeout' => 10_000_000_000,
            'Namespace' => 'default',
            'Attempt' => 1,
            'CronSchedule' => '',
            'ContinuedExecutionRunID' => '',
            'ParentWorkflowNamespace' => '',
            'ParentWorkflowExecution' => null,
            'Memo' => null,
            'SearchAttributes' => null,
            'BinaryChecksum' => '4301710877bf4b107429ee12de0922be',
        ]];

        return (new Message())
            ->setCommand('StartWorkflow')
            ->setOptions(\json_encode($options))
            ->setPayloads(self::encode($scenario['input']))
            ->setHeader(new Header());
    }

    private static function invokeActivity(array $scenario): Message
    {
        $options = [
            'name' => $scenario['activity'],
            'info' => [
                'TaskToken' => \base64_encode('bench-task-token'),
                'WorkflowType' => ['Name' => 'ActivityWorkflow'],
                'WorkflowNamespace' => 'default',
                'WorkflowExecution' => ['ID' => self::WORKFLOW_ID, 'RunID' => self::RUN_ID],
                'ActivityID' => '1',
                'ActivityType' => ['Name' => $scenario['activity']],
                'TaskQueue' => self::TASK_QUEUE,
                'HeartbeatTimeout' => 0,
                'ScheduledTime' => '2027-01-15T08:00:00.123456789Z',
                'StartedTime' => '2027-01-15T08:00:00.223456789Z',
                'Deadline' => '2027-01-15T08:00:10.223456789Z',
                'Attempt' => 1,
            ],
        ];

        return (new Message())
            ->setCommand('InvokeActivity')
            ->setOptions(\json_encode($options))
            ->setPayloads(self::encode($scenario['input']))
            ->setHeader(new Header());
    }

    private static function payloads(int $id, ?Payloads $payloads): Message
    {
        return (new Message())->setId($id)->setPayloads($payloads ?? new Payloads());
    }

    private static function values(int $id, mixed ...$values): Message
    {
        return self::payloads($id, self::encode($values));
    }

    private static function failure(int $id, Failure $failure): Message
    {
        return (new Message())->setId($id)->setFailure($failure);
    }

    private static function activityFailure(string $activity, int $id): Failure
    {
        return (new Failure())
            ->setMessage('activity error')
            ->setSource('GoSDK')
            ->setActivityFailureInfo(
                (new ActivityFailureInfo())
                    ->setActivityType((new ActivityType())->setName($activity))
                    ->setActivityId((string) $id)
                    ->setRetryState(RetryState::RETRY_STATE_MAXIMUM_ATTEMPTS_REACHED),
            )
            ->setCause(
                (new Failure())
                    ->setMessage('The activity failed')
                    ->setSource('PHPSDK')
                    ->setApplicationFailureInfo((new ApplicationFailureInfo())->setType('RuntimeException')),
            );
    }

    private static function encode(array $values): Payloads
    {
        $payloads = [];
        foreach ($values as $value) {
            $payloads[] = (new Payload())->setMetadata(['encoding' => 'json/plain'])->setData(\json_encode($value));
        }

        return (new Payloads())->setPayloads($payloads);
    }
}
