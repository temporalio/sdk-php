<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Nexus\Timeout;

use Carbon\CarbonInterval;
use PHPUnit\Framework\Attributes\Test;
use Temporal\Client\WorkflowClientInterface;
use Temporal\Client\WorkflowOptions;
use Temporal\Exception\Failure\NexusOperationFailure;
use Temporal\Exception\Failure\TimeoutFailure;
use Temporal\Nexus\Attribute\Operation;
use Temporal\Nexus\Attribute\Service;
use Temporal\Nexus\Attribute\ServiceHandler;
use Temporal\Nexus\Exception\ErrorType;
use Temporal\Nexus\Exception\HandlerException;
use Temporal\Nexus\Handler\OperationStartResult;
use Temporal\Nexus\Nexus;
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
class TimeoutTest extends TestCase
{
    #[Test]
    public function syncOperationRetriedPastTimeoutTimesOutOnCaller(
        State $state,
        WorkflowClientInterface $client,
        NexusEndpoints $endpoints,
    ): void {
        self::assertSame(TimeoutFailure::class, $this->callOperation($state, $client, $endpoints, 'alwaysRetry'));
    }

    #[Test]
    public function asyncOperationSlowerThanTimeoutTimesOutOnCaller(
        State $state,
        WorkflowClientInterface $client,
        NexusEndpoints $endpoints,
    ): void {
        self::assertSame(TimeoutFailure::class, $this->callOperation($state, $client, $endpoints, 'slowAsync'));
    }

    private function callOperation(
        State $state,
        WorkflowClientInterface $client,
        NexusEndpoints $endpoints,
        string $operation,
    ): string {
        $endpoint = $endpoints->register($state->namespace, __NAMESPACE__, 'nexus-timeout');

        $stub = $client->newUntypedWorkflowStub(
            'Extra_Nexus_Timeout_Caller',
            WorkflowOptions::new()
                ->withTaskQueue(__NAMESPACE__)
                ->withWorkflowExecutionTimeout(CarbonInterval::seconds(30)),
        );
        $client->start($stub, $endpoint->name, $operation);

        return $stub->getResult('string');
    }
}

#[Service(name: 'TimeoutService')]
interface TimeoutService
{
    #[Operation]
    public function alwaysRetry(string $input): string;

    #[Operation]
    public function slowAsync(string $input): string;
}

#[ServiceHandler(TimeoutService::class)]
class TimeoutServiceHandler
{
    public function alwaysRetry(string $input): string
    {
        throw HandlerException::create(ErrorType::Internal, 'retryable-internal-error');
    }

    public function slowAsync(NexusClient $client, string $input): OperationStartResult
    {
        return $client->startWorkflow(
            SlowHandlerWorkflow::class,
            WorkflowOptions::new()->withWorkflowId(Nexus::getStartDetails()->requestId),
        );
    }
}

#[WorkflowInterface]
class SlowHandlerWorkflow
{
    #[WorkflowMethod(name: 'Extra_Nexus_Timeout_SlowHandler')]
    public function handle(): string
    {
        Workflow::timer(CarbonInterval::seconds(15));
        return 'late';
    }
}

#[WorkflowInterface]
class TimeoutCallerWorkflow
{
    #[WorkflowMethod(name: 'Extra_Nexus_Timeout_Caller')]
    public function run(string $endpoint, string $operation): string
    {
        $stub = Workflow::newUntypedNexusServiceStub(
            NexusOperationOptions::new()
                ->withEndpoint($endpoint)
                ->withService('TimeoutService')
                ->withScheduleToCloseTimeout(CarbonInterval::seconds(3)),
        );

        try {
            $stub->execute($operation, ['payload'], 'string');
        } catch (NexusOperationFailure $e) {
            return \get_debug_type($e->getPrevious());
        }

        return 'no-exception';
    }
}
