<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Nexus\CancelAfterComplete;

use Carbon\CarbonInterval;
use PHPUnit\Framework\Attributes\Test;
use Temporal\Client\WorkflowClientInterface;
use Temporal\Client\WorkflowOptions;
use Temporal\Exception\Failure\CanceledFailure;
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
use Temporal\Tests\Acceptance\Extra\Nexus\NexusWorkerOptions;
use Temporal\Workflow;
use Temporal\Workflow\NexusOperationCancellationType;
use Temporal\Workflow\NexusOperationOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[Worker(options: [NexusWorkerOptions::class, 'default'])]
class CancelAfterCompleteTest extends TestCase
{
    #[Test]
    public function cancelAfterNaturalCompletionIsNoOp(
        State $state,
        WorkflowClientInterface $client,
        NexusEndpoints $endpoints,
    ): void {
        $endpoint = $endpoints->register($state->namespace, __NAMESPACE__, 'nexus-cancel-after-complete');

        $stub = $client->newUntypedWorkflowStub(
            'Extra_Nexus_Cancel_AfterComplete_Caller',
            WorkflowOptions::new()
                ->withTaskQueue(__NAMESPACE__)
                ->withWorkflowExecutionTimeout(CarbonInterval::seconds(60)),
        );

        $client->start($stub, $endpoint->name, 'payload');

        self::assertSame('completed:payload', $stub->getResult('string', timeout: 30));
    }
}

#[Service(name: 'CancelAfterCompleteService')]
interface CancelAfterCompleteService
{
    #[Operation]
    public function quick(string $input): string;
}

#[ServiceHandler(CancelAfterCompleteService::class)]
class CancelAfterCompleteServiceHandler
{
    public function quick(NexusClient $client, string $input): OperationStartResult
    {
        return $client->startWorkflow(
            CancelAfterCompleteHandlerWorkflow::class,
            WorkflowOptions::new()->withWorkflowId(Nexus::getStartDetails()->requestId),
            $input,
        );
    }
}

#[WorkflowInterface]
class CancelAfterCompleteHandlerWorkflow
{
    #[WorkflowMethod(name: 'Extra_Nexus_Cancel_AfterComplete_Handler')]
    public function handle(string $input)
    {
        yield Workflow::timer(CarbonInterval::milliseconds(50));
        return "completed:{$input}";
    }
}

#[WorkflowInterface]
class CancelAfterCompleteCallerWorkflow
{
    #[WorkflowMethod(name: 'Extra_Nexus_Cancel_AfterComplete_Caller')]
    public function run(string $endpoint, string $input)
    {
        $stub = Workflow::newNexusServiceStub(
            CancelAfterCompleteService::class,
            NexusOperationOptions::new()
                ->withEndpoint($endpoint)
                ->withScheduleToCloseTimeout(CarbonInterval::seconds(30))
                ->withCancellationType(NexusOperationCancellationType::WaitRequested),
        );

        $promise = null;
        $scope = Workflow::async(static function () use ($stub, $input, &$promise): void {
            $promise = $stub->quick($input);
        });

        try {
            $result = yield $promise;
        } catch (CanceledFailure) {
            return 'unexpected-cancel-before-completion';
        }

        $scope->cancel();

        yield Workflow::timer(CarbonInterval::milliseconds(50));

        return $result;
    }
}
