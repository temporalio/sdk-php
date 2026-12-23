<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Nexus\ReverseLinks;

use Carbon\CarbonInterval;
use PHPUnit\Framework\Attributes\Test;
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
use Temporal\Tests\Acceptance\Extra\Nexus\NexusWorkerOptions;
use Temporal\Workflow;
use Temporal\Workflow\NexusOperationOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[Worker(options: [NexusWorkerOptions::class, 'default'])]
class ReverseLinkTest extends TestCase
{
    #[Test]
    public function handlerWorkflowExecutionStartedCarriesCallbackLinkBackToCaller(
        State $state,
        WorkflowClientInterface $client,
        NexusEndpoints $endpoints,
    ): void {
        $endpoint = $endpoints->register($state->namespace, __NAMESPACE__, 'nexus-reverse-link');
        $handlerWorkflowId = 'nexus-reverse-link-handler-' . \bin2hex(\random_bytes(8));

        $callerStub = $client->newUntypedWorkflowStub(
            'Extra_Nexus_ReverseLinks_Caller',
            WorkflowOptions::new()
                ->withTaskQueue(__NAMESPACE__)
                ->withWorkflowExecutionTimeout(CarbonInterval::seconds(30)),
        );
        $client->start($callerStub, $endpoint->name, $handlerWorkflowId);

        self::assertSame('done', $callerStub->getResult('string'));

        $handlerExecution = $client->newUntypedRunningWorkflowStub($handlerWorkflowId)->describe()->info->execution;
        $startedEvent = $client->getWorkflowHistory($handlerExecution)->getHistory()->getEvents()[0];

        $linkedWorkflows = [];
        foreach ($startedEvent->getWorkflowExecutionStartedEventAttributes()->getCompletionCallbacks() as $callback) {
            foreach ($callback->getLinks() as $link) {
                $workflowEvent = $link->getWorkflowEvent();
                if ($workflowEvent !== null) {
                    $linkedWorkflows[] = [$workflowEvent->getNamespace(), $workflowEvent->getWorkflowId()];
                }
            }
        }

        self::assertContains([$state->namespace, $callerStub->getExecution()->getID()], $linkedWorkflows);
    }
}

#[Service(name: 'ReverseLinkService')]
interface ReverseLinkService
{
    #[Operation]
    public function backedByWorkflow(string $handlerWorkflowId): string;
}

#[ServiceHandler(ReverseLinkService::class)]
class ReverseLinkServiceHandler
{
    public function backedByWorkflow(NexusClient $client, string $handlerWorkflowId): OperationStartResult
    {
        return $client->startWorkflow(
            ReverseLinkHandlerWorkflow::class,
            WorkflowOptions::new()->withWorkflowId($handlerWorkflowId),
        );
    }
}

#[WorkflowInterface]
class ReverseLinkHandlerWorkflow
{
    #[WorkflowMethod(name: 'Extra_Nexus_ReverseLinks_Handler')]
    public function handle(): string
    {
        return 'done';
    }
}

#[WorkflowInterface]
class ReverseLinkCallerWorkflow
{
    #[WorkflowMethod(name: 'Extra_Nexus_ReverseLinks_Caller')]
    public function run(string $endpoint, string $handlerWorkflowId): string
    {
        $stub = Workflow::newNexusServiceStub(
            ReverseLinkService::class,
            NexusOperationOptions::new()
                ->withEndpoint($endpoint)
                ->withScheduleToCloseTimeout(CarbonInterval::seconds(20)),
        );

        return $stub->backedByWorkflow($handlerWorkflowId);
    }
}
