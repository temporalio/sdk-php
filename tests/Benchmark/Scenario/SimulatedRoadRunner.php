<?php

declare(strict_types=1);

namespace Temporal\Tests\Benchmark\Scenario;

use RoadRunner\Temporal\DTO\V1\Frame;
use RoadRunner\Temporal\DTO\V1\Message;
use Temporal\Api\Common\V1\ActivityType;
use Temporal\Api\Common\V1\Header;
use Temporal\Api\Common\V1\Payloads;
use Temporal\Api\Enums\V1\RetryState;
use Temporal\Api\Failure\V1\ActivityFailureInfo;
use Temporal\Api\Failure\V1\ApplicationFailureInfo;
use Temporal\Api\Failure\V1\CanceledFailureInfo;
use Temporal\Api\Failure\V1\Failure;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\DataConverterInterface;
use Temporal\DataConverter\EncodedValues;
use Temporal\Internal\Transport\Request\Cancel;
use Temporal\Internal\Transport\Request\CompleteWorkflow;
use Temporal\Internal\Transport\Request\ContinueAsNew;
use Temporal\Internal\Transport\Request\ExecuteActivity;
use Temporal\Internal\Transport\Request\ExecuteChildWorkflow;
use Temporal\Internal\Transport\Request\ExecuteLocalActivity;
use Temporal\Internal\Transport\Request\GetChildWorkflowExecution;
use Temporal\Internal\Transport\Request\GetVersion;
use Temporal\Internal\Transport\Request\NewTimer;
use Temporal\Internal\Transport\Request\SideEffect;
use Temporal\Internal\Transport\Request\UpsertMemo;
use Temporal\Internal\Transport\Request\UpsertSearchAttributes;
use Temporal\Internal\Transport\Request\UpsertTypedSearchAttributes;
use Temporal\Worker\Transport\Command\Client\UpdateResponse;
use Temporal\Worker\Transport\CommandBatch;
use Temporal\Worker\Transport\HostConnectionInterface;
use Temporal\Worker\WorkerFactoryInterface;

final class SimulatedRoadRunner implements HostConnectionInterface
{
    private const RR_ID = 'bench-rr-id';
    private const RUN_ID = '00000000-0000-4000-8000-000000000001';
    private const CHILD_RUN_ID = '00000000-0000-4000-8000-000000000002';
    private const WORKFLOW_ID = 'bench-workflow';
    private const FIRST_TICK = 1_800_000_000;
    private const FIRST_HISTORY_LENGTH = 3;
    private const EVENTS_PER_WORKFLOW_TASK = 6;
    private const BYTES_PER_EVENT = 200;
    private const WORKFLOW_TASKS_BEFORE_CHILD_RESULT = 1;
    private const VERSION = 1;
    private const INLINE_COMMANDS = [GetVersion::NAME, SideEffect::NAME, Cancel::NAME];
    private const CANCELED_AT_ONCE_COMMANDS = [ExecuteActivity::NAME, ExecuteLocalActivity::NAME, NewTimer::NAME];
    private const SILENT_COMMANDS = [
        UpsertMemo::NAME,
        UpsertSearchAttributes::NAME,
        UpsertTypedSearchAttributes::NAME,
        UpdateResponse::COMMAND_VALIDATED,
        UpdateResponse::COMMAND_COMPLETED,
    ];

    public ?Outcome $outcome = null;

    /** @var list<Message>|null */
    private ?array $next;

    /** @var list<list<Inbound>> */
    private array $rounds;

    /** @var array<int, array{Message, int}> */
    private array $pending = [];

    /** @var array<int, true> */
    private array $cancelable = [];

    private int $tick = 0;
    private int $historyLength = self::FIRST_HISTORY_LENGTH;
    private int $updates = 0;
    private bool $destroyed = false;
    private readonly DataConverterInterface $converter;

    public function __construct(
        private readonly Scenario $scenario,
    ) {
        $this->converter = DataConverter::createDefault();
        $this->rounds = $scenario->rounds;
        $this->next = [$this->startWorkflow()];
    }

    public function waitBatch(): ?CommandBatch
    {
        if ($this->next === null) {
            return null;
        }
        $messages = $this->next;
        $this->next = null;
        $tickTime = \gmdate('Y-m-d\TH:i:s\Z', self::FIRST_TICK + $this->tick);
        $historySize = $this->historyLength * self::BYTES_PER_EVENT;
        foreach ($messages as $message) {
            $message
                ->setRunId(self::RR_ID)
                ->setTaskQueue(WorkerFactoryInterface::DEFAULT_TASK_QUEUE)
                ->setTickTime($tickTime)
                ->setReplay($this->scenario->replay)
                ->setHistoryLength($this->historyLength)
                ->setHistorySize($historySize);
        }
        $context = ['taskQueue' => WorkerFactoryInterface::DEFAULT_TASK_QUEUE, 'tickTime' => $tickTime]
            + ($this->scenario->replay ? ['replay' => true] : [])
            + [
                'history_length' => $this->historyLength,
                'history_size' => $historySize,
                'rr_id' => self::RR_ID,
                'continue_as_new_suggested' => false,
            ];

        return new CommandBatch((new Frame())->setMessages($messages)->serializeToString(), $context);
    }

    public function send(string $frame): void
    {
        if ($this->destroyed) {
            return;
        }
        $inline = [];
        foreach (self::commands($frame) as $message) {
            $command = $message->getCommand();
            if (\in_array($command, self::SILENT_COMMANDS, true)) {
                continue;
            }
            if (\in_array($command, self::INLINE_COMMANDS, true)) {
                $inline = [...$inline, ...$this->respondInline($message)];
                continue;
            }
            if ($command === CompleteWorkflow::NAME) {
                $this->outcome = $message->hasFailure() ? Outcome::Failed : Outcome::Completed;
                continue;
            }
            if ($command === ContinueAsNew::NAME) {
                $this->outcome = Outcome::ContinuedAsNew;
                continue;
            }
            $this->schedule($message);
        }
        $this->next = match (true) {
            $inline !== [] => $inline,
            $this->outcome !== null => $this->destroy(),
            default => $this->nextWorkflowTask(),
        };
    }

    public function error(\Throwable $error): void
    {
        throw $error;
    }

    /**
     * @return list<Message>
     */
    private static function commands(string $frame): array
    {
        $decoded = new Frame();
        $decoded->mergeFromString($frame);
        $commands = [];
        foreach ($decoded->getMessages() as $message) {
            if ($message->getCommand() !== '') {
                $commands[] = $message;
            }
        }

        return $commands;
    }

    /**
     * @return list<Message>
     */
    private function respondInline(Message $message): array
    {
        $id = (int) $message->getId();

        return match ($message->getCommand()) {
            GetVersion::NAME => [$this->values($id, self::VERSION)],
            SideEffect::NAME => [self::payloads($id, $message->getPayloads())],
            Cancel::NAME => $this->cancel($id, \json_decode($message->getOptions(), true)['ids']),
        };
    }

    /**
     * @param list<int> $ids
     * @return list<Message>
     */
    private function cancel(int $id, array $ids): array
    {
        $responses = [$this->values($id, 'completed')];
        foreach ($ids as $canceled) {
            if (!isset($this->cancelable[$canceled])) {
                continue;
            }
            unset($this->cancelable[$canceled], $this->pending[$canceled]);
            $failure = (new Failure())->setMessage('canceled')->setCanceledFailureInfo(new CanceledFailureInfo());
            $responses[] = self::failure($canceled, $failure);
        }

        return $responses;
    }

    private function schedule(Message $message): void
    {
        $id = (int) $message->getId();
        $command = $message->getCommand();
        if (\in_array($command, self::CANCELED_AT_ONCE_COMMANDS, true)) {
            $this->cancelable[$id] = true;
        }
        $this->pending[$id] = match ($command) {
            ExecuteActivity::NAME => [$this->activityResult($id, $message), 0],
            ExecuteLocalActivity::NAME => [self::payloads($id, $message->getPayloads()), 0],
            NewTimer::NAME => [(new Message())->setId($id), 0],
            ExecuteChildWorkflow::NAME => [self::payloads($id, $message->getPayloads()), self::WORKFLOW_TASKS_BEFORE_CHILD_RESULT],
            GetChildWorkflowExecution::NAME => [$this->values($id, ['ID' => self::WORKFLOW_ID . '-child', 'RunID' => self::CHILD_RUN_ID]), 0],
            default => throw new \RuntimeException("Unexpected command $command"),
        };
    }

    private function activityResult(int $id, Message $message): Message
    {
        $activity = \json_decode($message->getOptions(), true)['name'];
        if ($activity !== $this->scenario->failingActivity) {
            return self::payloads($id, $message->getPayloads());
        }

        return self::failure($id, self::activityFailure($activity, $id));
    }

    /**
     * @return list<Message>
     */
    private function nextWorkflowTask(): array
    {
        $round = \array_shift($this->rounds);
        $messages = $round === null ? $this->resolvePending() : \array_map($this->inbound(...), $round);
        if ($messages === []) {
            throw new \RuntimeException('The workflow waits for nothing');
        }
        if ($round === null || !self::isQueryRound($round)) {
            $this->tick++;
            $this->historyLength += self::EVENTS_PER_WORKFLOW_TASK;
        }

        return $messages;
    }

    /**
     * @param list<Inbound> $round
     */
    private static function isQueryRound(array $round): bool
    {
        foreach ($round as $inbound) {
            if ($inbound->command !== Inbound::QUERY) {
                return false;
            }
        }

        return true;
    }

    /**
     * @return list<Message>
     */
    private function resolvePending(): array
    {
        $ready = [];
        while ($ready === [] && $this->pending !== []) {
            foreach ($this->pending as $id => [$response, $workflowTasksLeft]) {
                if ($workflowTasksLeft === 0) {
                    $ready[] = $response;
                    unset($this->pending[$id], $this->cancelable[$id]);
                    continue;
                }
                $this->pending[$id][1] = $workflowTasksLeft - 1;
            }
        }

        return $ready;
    }

    /**
     * @return list<Message>
     */
    private function destroy(): array
    {
        $this->destroyed = true;

        return [(new Message())->setCommand('DestroyWorkflow')->setOptions(\json_encode(['runId' => self::RUN_ID]))];
    }

    private function inbound(Inbound $inbound): Message
    {
        $options = ['runId' => self::RUN_ID];
        if ($inbound->name !== null) {
            $options['name'] = $inbound->name;
        }
        if ($inbound->command === Inbound::UPDATE) {
            $options += ['updateId' => 'update-' . ++$this->updates, 'type' => 'validate_execute'];
        }

        return (new Message())
            ->setCommand($inbound->command)
            ->setOptions(\json_encode($options))
            ->setPayloads(EncodedValues::fromValues($inbound->args, $this->converter)->toPayloads())
            ->setHeader(new Header());
    }

    private function startWorkflow(): Message
    {
        $options = ['info' => [
            'WorkflowExecution' => ['ID' => self::WORKFLOW_ID, 'RunID' => self::RUN_ID],
            'WorkflowType' => ['Name' => $this->scenario->workflowType()],
            'TaskQueueName' => WorkerFactoryInterface::DEFAULT_TASK_QUEUE,
            'WorkflowExecutionTimeout' => 0,
            'WorkflowRunTimeout' => 0,
            'WorkflowTaskTimeout' => 10_000_000_000,
            'Namespace' => 'default',
            'Attempt' => 1,
            'CronSchedule' => '',
            'ContinuedExecutionRunID' => '',
            'FirstRunID' => self::RUN_ID,
            'OriginalRunID' => self::RUN_ID,
            'ParentWorkflowNamespace' => '',
            'ParentWorkflowExecution' => null,
            'Memo' => null,
            'SearchAttributes' => null,
        ]];

        return (new Message())
            ->setCommand('StartWorkflow')
            ->setOptions(\json_encode($options))
            ->setPayloads(EncodedValues::fromValues($this->scenario->input, $this->converter)->toPayloads())
            ->setHeader(new Header());
    }

    private static function payloads(int $id, ?Payloads $payloads): Message
    {
        return (new Message())->setId($id)->setPayloads($payloads ?? new Payloads());
    }

    private function values(int $id, mixed $value): Message
    {
        return self::payloads($id, EncodedValues::fromValues([$value], $this->converter)->toPayloads());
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
}
