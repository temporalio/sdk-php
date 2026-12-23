<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Nexus\MultipleCallers;

use Carbon\CarbonInterval;
use PHPUnit\Framework\Attributes\Test;
use Temporal\Api\Enums\V1\EventType;
use Temporal\Client\WorkflowClientInterface;
use Temporal\Client\WorkflowOptions;
use Temporal\Common\WorkflowIdConflictPolicy;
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
class MultipleCallersTest extends TestCase
{
    use NexusHistoryAssertions;

    #[Test]
    public function twoCallersShareOneAsyncHandlerWorkflow(
        State $state,
        WorkflowClientInterface $client,
        NexusEndpoints $endpoints,
    ): void {
        $endpoint = $endpoints->register($state->namespace, __NAMESPACE__, 'nexus-shared-async');

        $handlerWorkflowId = 'shared-handler-' . \bin2hex(\random_bytes(8));

        $callerA = $client->newUntypedWorkflowStub(
            'Extra_Nexus_MultipleCallers_Caller',
            WorkflowOptions::new()
                ->withTaskQueue(__NAMESPACE__)
                ->withWorkflowExecutionTimeout(CarbonInterval::seconds(20)),
        );

        $callerB = $client->newUntypedWorkflowStub(
            'Extra_Nexus_MultipleCallers_Caller',
            WorkflowOptions::new()
                ->withTaskQueue(__NAMESPACE__)
                ->withWorkflowExecutionTimeout(CarbonInterval::seconds(20)),
        );

        $client->start($callerA, $endpoint->name, $handlerWorkflowId);
        $client->start($callerB, $endpoint->name, $handlerWorkflowId);

        self::assertTrue(self::historyContains($client, $callerA, EventType::EVENT_TYPE_NEXUS_OPERATION_STARTED));
        self::assertTrue(self::historyContains($client, $callerB, EventType::EVENT_TYPE_NEXUS_OPERATION_STARTED));
        $client->newUntypedRunningWorkflowStub($handlerWorkflowId)->signal('unblock');

        self::assertSame('shared-handler-result', $callerA->getResult('string'));
        self::assertSame('shared-handler-result', $callerB->getResult('string'));
    }
}

#[Service(name: 'SharedAsyncService')]
interface SharedAsyncService
{
    #[Operation]
    public function run(string $handlerWorkflowId): string;
}

#[ServiceHandler(SharedAsyncService::class)]
class SharedAsyncServiceHandler
{
    public function run(NexusClient $client, string $handlerWorkflowId): OperationStartResult
    {
        return $client->startWorkflow(
            SharedHandlerWorkflow::class,
            WorkflowOptions::new()
                ->withWorkflowId($handlerWorkflowId)
                ->withWorkflowIdConflictPolicy(WorkflowIdConflictPolicy::UseExisting),
            $handlerWorkflowId,
        );
    }
}

#[WorkflowInterface]
class SharedHandlerWorkflow
{
    private bool $unblocked = false;

    #[WorkflowMethod(name: 'Extra_Nexus_MultipleCallers_SharedHandler')]
    public function handle(string $input): string
    {
        Workflow::await(fn() => $this->unblocked);
        return 'shared-handler-result';
    }

    #[SignalMethod(name: 'unblock')]
    public function unblock(): void
    {
        $this->unblocked = true;
    }
}

#[WorkflowInterface]
class MultipleCallersCallerWorkflow
{
    #[WorkflowMethod(name: 'Extra_Nexus_MultipleCallers_Caller')]
    public function run(string $endpoint, string $handlerWorkflowId): string
    {
        $stub = Workflow::newNexusServiceStub(
            SharedAsyncService::class,
            NexusOperationOptions::new()
                ->withEndpoint($endpoint)
                ->withScheduleToCloseTimeout(CarbonInterval::seconds(15)),
        );

        return $stub->run($handlerWorkflowId);
    }
}
