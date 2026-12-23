<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Nexus\ParallelMixed;

use Carbon\CarbonInterval;
use PHPUnit\Framework\Attributes\Test;
use Temporal\Api\Enums\V1\EventType;
use Temporal\Client\WorkflowClientInterface;
use Temporal\Client\WorkflowOptions;
use Temporal\Nexus\Attribute\Operation;
use Temporal\Nexus\Attribute\Service;
use Temporal\Nexus\Attribute\ServiceHandler;
use Temporal\Nexus\Handler\OperationStartResult;
use Temporal\Nexus\NexusClient;
use Temporal\Tests\Acceptance\App\Attribute\Worker;
use Temporal\Tests\Acceptance\App\Runtime\State;
use Temporal\Tests\Acceptance\App\TestCase;
use Temporal\Tests\Acceptance\Extra\Nexus\NexusEndpoints;
use Temporal\Tests\Acceptance\Extra\Nexus\NexusHistoryAssertions;
use Temporal\Tests\Acceptance\Extra\Nexus\NexusWorkerOptions;
use Temporal\Workflow;
use Temporal\Workflow\NexusOperationOptions;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[Worker(options: [NexusWorkerOptions::class, 'default'])]
class MixedSyncAsyncTest extends TestCase
{
    use NexusHistoryAssertions;

    #[Test]
    public function syncAndAsyncOpsResolveTogetherInPromiseAll(
        State $state,
        WorkflowClientInterface $client,
        NexusEndpoints $endpoints,
    ): void {
        $endpoint = $endpoints->register($state->namespace, __NAMESPACE__, 'nexus-mixed');
        $handlerWorkflowId = 'nexus-mixed-handler-' . \bin2hex(\random_bytes(8));

        $stub = $client->newUntypedWorkflowStub(
            'Extra_Nexus_ParallelMixed_Caller',
            WorkflowOptions::new()
                ->withTaskQueue(__NAMESPACE__)
                ->withWorkflowExecutionTimeout(CarbonInterval::seconds(45)),
        );
        $client->start($stub, $endpoint->name, $handlerWorkflowId);

        self::assertTrue(self::historyContains($client, $stub, EventType::EVENT_TYPE_NEXUS_OPERATION_STARTED));
        $client->newUntypedRunningWorkflowStub($handlerWorkflowId)->signal('finish');

        self::assertSame('sync=ok-x|async=done', $stub->getResult('string'));

        $history = $client->getWorkflowHistory($stub->getExecution())->getHistory();
        self::assertSame(
            ['scheduled' => 2, 'started' => 1, 'completed' => 2],
            [
                'scheduled' => self::countEvents($history, EventType::EVENT_TYPE_NEXUS_OPERATION_SCHEDULED),
                'started' => self::countEvents($history, EventType::EVENT_TYPE_NEXUS_OPERATION_STARTED),
                'completed' => self::countEvents($history, EventType::EVENT_TYPE_NEXUS_OPERATION_COMPLETED),
            ],
        );
    }
}

#[Service(name: 'MixedSyncAsyncService')]
interface MixedSyncAsyncService
{
    #[Operation]
    public function syncOp(string $tag): string;

    #[Operation]
    public function asyncOp(string $handlerWorkflowId): string;
}

#[ServiceHandler(MixedSyncAsyncService::class)]
class MixedSyncAsyncServiceHandler
{
    public function syncOp(string $tag): string
    {
        return 'ok-' . $tag;
    }

    public function asyncOp(NexusClient $client, string $handlerWorkflowId): OperationStartResult
    {
        return $client->startWorkflow(
            MixedAsyncHandlerWorkflow::class,
            WorkflowOptions::new()->withWorkflowId($handlerWorkflowId),
        );
    }
}

#[WorkflowInterface]
class MixedAsyncHandlerWorkflow
{
    private bool $finished = false;

    #[WorkflowMethod(name: 'Extra_Nexus_ParallelMixed_AsyncHandler')]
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
class MixedSyncAsyncCallerWorkflow
{
    #[WorkflowMethod(name: 'Extra_Nexus_ParallelMixed_Caller')]
    public function run(string $endpoint, string $handlerWorkflowId): string
    {
        $stub = Workflow::newNexusServiceStub(
            MixedSyncAsyncService::class,
            NexusOperationOptions::new()
                ->withEndpoint($endpoint)
                ->withScheduleToCloseTimeout(CarbonInterval::seconds(30)),
        );

        [$syncResult, $asyncResult] = Workflow::all([
            Workflow::async(static fn(): string => $stub->syncOp('x')),
            Workflow::async(static fn(): string => $stub->asyncOp($handlerWorkflowId)),
        ]);

        return "sync={$syncResult}|async={$asyncResult}";
    }
}
