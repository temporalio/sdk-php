<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Nexus\Replay;

use Carbon\CarbonInterval;
use PHPUnit\Framework\Attributes\Test;
use Temporal\Api\Enums\V1\EventType;
use Temporal\Client\WorkflowClientInterface;
use Temporal\Client\WorkflowOptions;
use Temporal\Client\WorkflowStubInterface;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Exception\Failure\NexusOperationFailure;
use Temporal\Nexus\Attribute\Operation;
use Temporal\Nexus\Attribute\Service;
use Temporal\Nexus\Attribute\ServiceHandler;
use Temporal\Nexus\Handler\OperationStartResult;
use Temporal\Nexus\Nexus;
use Temporal\Nexus\NexusClient;
use Temporal\Testing\Replay\Exception\ReplayerException;
use Temporal\Testing\Replay\WorkflowReplayer;
use Temporal\Tests\Acceptance\App\Attribute\Worker;
use Temporal\Tests\Acceptance\App\Runtime\State;
use Temporal\Tests\Acceptance\App\TestCase;
use Temporal\Tests\Acceptance\Extra\Nexus\NexusEndpoints;
use Temporal\Tests\Acceptance\Extra\Nexus\NexusHistoryAssertions;
use Temporal\Tests\Acceptance\Extra\Nexus\NexusWorkerOptions;
use Temporal\Workflow;
use Temporal\Workflow\NexusOperationCancellationType;
use Temporal\Workflow\NexusOperationOptions;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[Worker(options: [NexusWorkerOptions::class, 'default'])]
class ReplayTest extends TestCase
{
    use NexusHistoryAssertions;

    #[Test]
    public function asyncOperationReplaysCleanly(
        State $state,
        WorkflowClientInterface $client,
        NexusEndpoints $endpoints,
    ): void {
        $handlerWorkflowId = 'nexus-replay-handler-' . \bin2hex(\random_bytes(8));
        $stub = $this->startCaller($state, $client, $endpoints, 'Extra_Nexus_Replay_AsyncCaller', $handlerWorkflowId);

        self::assertTrue(self::historyContains($client, $stub, EventType::EVENT_TYPE_NEXUS_OPERATION_STARTED));
        $client->newUntypedRunningWorkflowStub($handlerWorkflowId)->signal('finish');
        self::assertSame('done', $stub->getResult('string'));

        $history = $client->getWorkflowHistory($stub->getExecution())->getHistory();
        self::assertContainsEvents(
            $history,
            [
                EventType::EVENT_TYPE_NEXUS_OPERATION_SCHEDULED,
                EventType::EVENT_TYPE_NEXUS_OPERATION_STARTED,
                EventType::EVENT_TYPE_NEXUS_OPERATION_COMPLETED,
            ],
            'async caller history',
        );

        (new WorkflowReplayer())->replayHistory($history);
    }

    #[Test]
    public function syncOperationReplaysFromServerAndJsonAndRejectsMutation(
        State $state,
        WorkflowClientInterface $client,
        NexusEndpoints $endpoints,
    ): void {
        $stub = $this->startCaller($state, $client, $endpoints, 'Extra_Nexus_Replay_SyncCaller', 'world');
        self::assertSame('Hello, world!', $stub->getResult('string'));

        $history = $client->getWorkflowHistory($stub->getExecution())->getHistory();
        $replayer = new WorkflowReplayer();
        $replayer->replayHistory($history);

        $file = \dirname(__DIR__, 4) . '/runtime/tests/nexus-sync-history.json';
        if (!\is_dir(\dirname($file))) {
            \mkdir(\dirname($file), recursive: true);
        }
        try {
            $replayer->downloadHistory('Extra_Nexus_Replay_SyncCaller', $stub->getExecution(), $file);
            $replayer->replayFromJSON('Extra_Nexus_Replay_SyncCaller', $file);
        } finally {
            if (\is_file($file)) {
                \unlink($file);
            }
        }

        $mutated = 0;
        foreach ($history->getEvents() as $event) {
            if ($event->getEventType() === EventType::EVENT_TYPE_NEXUS_OPERATION_SCHEDULED) {
                $attributes = $event->getNexusOperationScheduledEventAttributes();
                self::assertSame('greet', $attributes->getOperation());
                $attributes->setOperation('mutatedOperationName');
                $mutated++;
            }
        }
        self::assertSame(1, $mutated);

        $this->expectException(ReplayerException::class);
        $replayer->replayHistory($history);
    }

    #[Test]
    public function cancelledOperationReplaysCleanly(
        State $state,
        WorkflowClientInterface $client,
        NexusEndpoints $endpoints,
    ): void {
        $stub = $this->startCaller($state, $client, $endpoints, 'Extra_Nexus_Replay_CancelCaller', 'world');
        self::assertSame('cancelled', $stub->getResult('string'));

        $history = $client->getWorkflowHistory($stub->getExecution())->getHistory();
        self::assertContainsEvents(
            $history,
            [
                EventType::EVENT_TYPE_NEXUS_OPERATION_SCHEDULED,
                EventType::EVENT_TYPE_NEXUS_OPERATION_CANCEL_REQUESTED,
                EventType::EVENT_TYPE_NEXUS_OPERATION_CANCELED,
            ],
            'cancelled caller history',
        );

        (new WorkflowReplayer())->replayHistory($history);
    }

    private function startCaller(
        State $state,
        WorkflowClientInterface $client,
        NexusEndpoints $endpoints,
        string $workflowType,
        string $input,
    ): WorkflowStubInterface {
        $endpoint = $endpoints->register($state->namespace, __NAMESPACE__, 'nexus-replay');

        $stub = $client->newUntypedWorkflowStub(
            $workflowType,
            WorkflowOptions::new()
                ->withTaskQueue(__NAMESPACE__)
                ->withWorkflowExecutionTimeout(CarbonInterval::seconds(30)),
        );
        $client->start($stub, $endpoint->name, $input);

        return $stub;
    }
}

#[Service(name: 'ReplaySyncService')]
interface ReplaySyncService
{
    #[Operation]
    public function greet(string $name): string;
}

#[ServiceHandler(ReplaySyncService::class)]
class ReplaySyncServiceHandler
{
    public function greet(string $name): string
    {
        return "Hello, {$name}!";
    }
}

#[Service(name: 'ReplayAsyncService')]
interface ReplayAsyncService
{
    #[Operation]
    public function waitForSignal(string $handlerWorkflowId): string;
}

#[ServiceHandler(ReplayAsyncService::class)]
class ReplayAsyncServiceHandler
{
    public function waitForSignal(NexusClient $client, string $handlerWorkflowId): OperationStartResult
    {
        return $client->startWorkflow(
            ReplayAsyncHandlerWorkflow::class,
            WorkflowOptions::new()->withWorkflowId($handlerWorkflowId),
        );
    }
}

#[WorkflowInterface]
class ReplayAsyncHandlerWorkflow
{
    private bool $finished = false;

    #[WorkflowMethod(name: 'Extra_Nexus_Replay_AsyncHandler')]
    public function handle(): string
    {
        Workflow::await(fn(): bool => $this->finished);
        return 'done';
    }

    #[SignalMethod]
    public function finish(): void
    {
        $this->finished = true;
    }
}

#[WorkflowInterface]
class ReplaySyncCallerWorkflow
{
    #[WorkflowMethod(name: 'Extra_Nexus_Replay_SyncCaller')]
    public function run(string $endpoint, string $name): string
    {
        Workflow::timer(CarbonInterval::milliseconds(50));

        $stub = Workflow::newNexusServiceStub(
            ReplaySyncService::class,
            NexusOperationOptions::new()
                ->withEndpoint($endpoint)
                ->withScheduleToCloseTimeout(CarbonInterval::seconds(20)),
        );
        return $stub->greet($name);
    }
}

#[WorkflowInterface]
class ReplayAsyncCallerWorkflow
{
    #[WorkflowMethod(name: 'Extra_Nexus_Replay_AsyncCaller')]
    public function run(string $endpoint, string $handlerWorkflowId): string
    {
        $stub = Workflow::newNexusServiceStub(
            ReplayAsyncService::class,
            NexusOperationOptions::new()
                ->withEndpoint($endpoint)
                ->withScheduleToCloseTimeout(CarbonInterval::seconds(20)),
        );
        return $stub->waitForSignal($handlerWorkflowId);
    }
}

#[Service(name: 'ReplayCancelService')]
interface ReplayCancelService
{
    #[Operation]
    public function longRunning(string $input): string;
}

#[ServiceHandler(ReplayCancelService::class)]
class ReplayCancelServiceHandler
{
    public function longRunning(NexusClient $client, string $input): OperationStartResult
    {
        return $client->startWorkflow(
            ReplayCancelHandlerWorkflow::class,
            WorkflowOptions::new()->withWorkflowId(Nexus::getStartDetails()->requestId),
            $input,
        );
    }
}

#[WorkflowInterface]
class ReplayCancelHandlerWorkflow
{
    #[WorkflowMethod(name: 'Extra_Nexus_Replay_CancelHandler')]
    public function handle(string $input): string
    {
        Workflow::timer(CarbonInterval::seconds(30));
        return "completed:{$input}";
    }
}

#[WorkflowInterface]
class ReplayCancelCallerWorkflow
{
    #[WorkflowMethod(name: 'Extra_Nexus_Replay_CancelCaller')]
    public function run(string $endpoint, string $input): string
    {
        $stub = Workflow::newNexusServiceStub(
            ReplayCancelService::class,
            NexusOperationOptions::new()
                ->withEndpoint($endpoint)
                ->withScheduleToCloseTimeout(CarbonInterval::seconds(60))
                ->withCancellationType(NexusOperationCancellationType::WaitCompleted),
        );

        $failure = null;
        $completed = false;
        $scope = Workflow::async(static function () use ($stub, $input, &$failure, &$completed): void {
            try {
                $stub->longRunning($input);
                $completed = true;
            } catch (NexusOperationFailure $e) {
                $failure = $e;
            }
        });

        Workflow::timer(CarbonInterval::seconds(NexusWorkerOptions::PRE_CANCEL_TIMER_SECONDS));
        $scope->cancel();

        Workflow::await(static function () use (&$completed, &$failure): bool {
            return $completed || $failure !== null;
        });

        if ($failure === null) {
            return 'unexpected-completion';
        }

        if ($failure->getPrevious() instanceof CanceledFailure) {
            return 'cancelled';
        }

        throw $failure;
    }
}
