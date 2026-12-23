<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Nexus\AsyncFailure;

use Carbon\CarbonInterval;
use PHPUnit\Framework\Attributes\Test;
use Temporal\Api\Enums\V1\EventType;
use Temporal\Client\WorkflowClientInterface;
use Temporal\Client\WorkflowOptions;
use Temporal\Client\WorkflowStubInterface;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Exception\Failure\NexusOperationFailure;
use Temporal\Exception\Failure\TemporalFailure;
use Temporal\Exception\Failure\TerminatedFailure;
use Temporal\Nexus\Attribute\Operation;
use Temporal\Nexus\Attribute\Service;
use Temporal\Nexus\Attribute\ServiceHandler;
use Temporal\Nexus\Handler\OperationStartResult;
use Temporal\Nexus\Nexus;
use Temporal\Nexus\NexusClient;
use Temporal\Tests\Acceptance\App\Attribute\Worker;
use Temporal\Tests\Acceptance\App\Runtime\State;
use Temporal\Tests\Acceptance\App\TestCase;
use Temporal\Tests\Acceptance\Extra\Nexus\NexusEndpoints;
use Temporal\Tests\Acceptance\Extra\Nexus\NexusHistoryAssertions;
use Temporal\Tests\Acceptance\Extra\Nexus\NexusWorkerOptions;
use Temporal\Workflow;
use Temporal\Workflow\NexusOperationOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[Worker(options: [NexusWorkerOptions::class, 'default'])]
class AsyncFailureTest extends TestCase
{
    use NexusHistoryAssertions;

    #[Test]
    public function callerReceivesFailureWhenHandlerWorkflowThrows(
        State $state,
        WorkflowClientInterface $client,
        NexusEndpoints $endpoints,
    ): void {
        $caller = $this->startCaller($state, $client, $endpoints, 'fail');

        self::assertSame(
            ApplicationFailure::class . ":BusinessError: handler-workflow-failed\n\nnonRetryable=true",
            $caller->getResult('string'),
        );
    }

    #[Test]
    public function callerReceivesFailureWhenHandlerWorkflowTerminated(
        State $state,
        WorkflowClientInterface $client,
        NexusEndpoints $endpoints,
    ): void {
        $caller = $this->startCaller($state, $client, $endpoints, 'block');

        self::assertTrue(self::historyContains($client, $caller, EventType::EVENT_TYPE_NEXUS_OPERATION_STARTED));
        $client->newUntypedRunningWorkflowStub(self::scheduledRequestId($client, $caller))->terminate('test-terminate');

        self::assertSame(
            TerminatedFailure::class . ':operation terminated',
            $caller->getResult('string'),
        );
    }

    private function startCaller(
        State $state,
        WorkflowClientInterface $client,
        NexusEndpoints $endpoints,
        string $operation,
    ): WorkflowStubInterface {
        $endpoint = $endpoints->register($state->namespace, __NAMESPACE__, 'nexus-async-handler-' . $operation);

        $caller = $client->newUntypedWorkflowStub(
            'Extra_Nexus_AsyncFailure_Caller',
            WorkflowOptions::new()
                ->withTaskQueue(__NAMESPACE__)
                ->withWorkflowExecutionTimeout(CarbonInterval::seconds(15)),
        );

        $client->start($caller, $endpoint->name, $operation);

        return $caller;
    }
}

#[Service(name: 'AsyncFailureService')]
interface AsyncFailureService
{
    #[Operation]
    public function fail(string $input): string;

    #[Operation]
    public function block(string $input): string;
}

#[ServiceHandler(AsyncFailureService::class)]
class AsyncFailureServiceHandler
{
    public function fail(NexusClient $client, string $input): OperationStartResult
    {
        return $client->startWorkflow(
            FailingHandlerWorkflow::class,
            WorkflowOptions::new()->withWorkflowId(Nexus::getStartDetails()->requestId),
            $input,
        );
    }

    public function block(NexusClient $client, string $input): OperationStartResult
    {
        return $client->startWorkflow(
            BlockingHandlerWorkflow::class,
            WorkflowOptions::new()->withWorkflowId(Nexus::getStartDetails()->requestId),
            $input,
        );
    }
}

#[WorkflowInterface]
class FailingHandlerWorkflow
{
    #[WorkflowMethod(name: 'Extra_Nexus_AsyncFailure_FailingHandler')]
    public function handle(string $input): void
    {
        Workflow::timer(CarbonInterval::milliseconds(50));
        throw new ApplicationFailure('handler-workflow-failed', 'BusinessError', true);
    }
}

#[WorkflowInterface]
class BlockingHandlerWorkflow
{
    #[WorkflowMethod(name: 'Extra_Nexus_AsyncFailure_BlockingHandler')]
    public function handle(string $input): string
    {
        Workflow::timer(CarbonInterval::seconds(30));
        return "should-never-reach:{$input}";
    }
}

#[WorkflowInterface]
class AsyncFailureCallerWorkflow
{
    #[WorkflowMethod(name: 'Extra_Nexus_AsyncFailure_Caller')]
    public function run(string $endpoint, string $operation): string
    {
        $stub = Workflow::newUntypedNexusServiceStub(
            NexusOperationOptions::new()
                ->withEndpoint($endpoint)
                ->withService('AsyncFailureService')
                ->withScheduleToCloseTimeout(CarbonInterval::seconds(12)),
        );

        try {
            $stub->execute($operation, ['payload'], 'string');
        } catch (NexusOperationFailure $e) {
            $cause = $e->getPrevious();
            if (!$cause instanceof TemporalFailure) {
                return 'unexpected-cause:' . ($cause === null ? 'null' : $cause::class);
            }

            return $cause::class . ':' . $cause->getOriginalMessage();
        }

        return 'unexpected:no-exception';
    }
}
