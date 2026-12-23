<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Nexus\ParallelCancel;

use Carbon\CarbonInterval;
use PHPUnit\Framework\Attributes\Test;
use Temporal\Api\Enums\V1\EventType;
use Temporal\Client\WorkflowClientInterface;
use Temporal\Client\WorkflowOptions;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Exception\Failure\NexusOperationFailure;
use Temporal\Nexus\Attribute\Operation;
use Temporal\Nexus\Attribute\Service;
use Temporal\Nexus\Attribute\ServiceHandler;
use Temporal\Nexus\Handler\OperationStartResult;
use Temporal\Nexus\Nexus;
use Temporal\Nexus\NexusClient;
use Temporal\Promise;
use Temporal\Tests\Acceptance\App\Attribute\Worker;
use Temporal\Tests\Acceptance\App\Runtime\State;
use Temporal\Tests\Acceptance\App\TestCase;
use Temporal\Tests\Acceptance\Extra\Nexus\NexusEndpoints;
use Temporal\Tests\Acceptance\Extra\Nexus\NexusHistoryAssertions;
use Temporal\Tests\Acceptance\Extra\Nexus\NexusWorkerOptions;
use Temporal\Workflow;
use Temporal\Workflow\NexusOperationCancellationType;
use Temporal\Workflow\NexusOperationOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[Worker(options: [NexusWorkerOptions::class, 'default'])]
class CancelPropagationTest extends TestCase
{
    use NexusHistoryAssertions;

    #[Test]
    public function cancellingScopeWithPromiseAllCancelsAllSiblings(
        State $state,
        WorkflowClientInterface $client,
        NexusEndpoints $endpoints,
    ): void {
        $endpoint = $endpoints->register($state->namespace, __NAMESPACE__, 'nexus-cancel-prop');

        $stub = $client->newUntypedWorkflowStub(
            'Extra_Nexus_ParallelCancel_Caller',
            WorkflowOptions::new()
                ->withTaskQueue(__NAMESPACE__)
                ->withWorkflowExecutionTimeout(CarbonInterval::seconds(60)),
        );
        $client->start($stub, $endpoint->name);

        self::assertSame('cancelled', $stub->getResult('string'));

        $history = $client->getWorkflowHistory($stub->getExecution())->getHistory();
        self::assertSame(
            ['scheduled' => 3, 'cancelRequested' => 3, 'canceled' => 3, 'completed' => 0],
            [
                'scheduled' => self::countEvents($history, EventType::EVENT_TYPE_NEXUS_OPERATION_SCHEDULED),
                'cancelRequested' => self::countEvents($history, EventType::EVENT_TYPE_NEXUS_OPERATION_CANCEL_REQUESTED),
                'canceled' => self::countEvents($history, EventType::EVENT_TYPE_NEXUS_OPERATION_CANCELED),
                'completed' => self::countEvents($history, EventType::EVENT_TYPE_NEXUS_OPERATION_COMPLETED),
            ],
        );
    }
}

#[Service(name: 'CancelPropagationService')]
interface CancelPropagationService
{
    #[Operation]
    public function longRunning(string $input): string;
}

#[ServiceHandler(CancelPropagationService::class)]
class CancelPropagationServiceHandler
{
    public function longRunning(NexusClient $client, string $input): OperationStartResult
    {
        return $client->startWorkflow(
            CancelPropagationHandlerWorkflow::class,
            WorkflowOptions::new()->withWorkflowId(Nexus::getStartDetails()->requestId),
            $input,
        );
    }
}

#[WorkflowInterface]
class CancelPropagationHandlerWorkflow
{
    #[WorkflowMethod(name: 'Extra_Nexus_ParallelCancel_Handler')]
    public function handle(string $input): string
    {
        Workflow::timer(CarbonInterval::seconds(45));
        return "completed:{$input}";
    }
}

#[WorkflowInterface]
class CancelPropagationCallerWorkflow
{
    #[WorkflowMethod(name: 'Extra_Nexus_ParallelCancel_Caller')]
    public function run(string $endpoint): string
    {
        $stub = Workflow::newUntypedNexusServiceStub(
            NexusOperationOptions::new()
                ->withEndpoint($endpoint)
                ->withService('CancelPropagationService')
                ->withScheduleToCloseTimeout(CarbonInterval::seconds(60))
                ->withCancellationType(NexusOperationCancellationType::WaitCompleted),
        );

        $promises = [];
        $combined = null;
        $scope = Workflow::async(static function () use ($stub, &$combined, &$promises): void {
            $promises = [
                $stub->executeAsync('longRunning', ['a'], 'string'),
                $stub->executeAsync('longRunning', ['b'], 'string'),
                $stub->executeAsync('longRunning', ['c'], 'string'),
            ];
            $combined = Promise::all($promises);
        });

        Workflow::timer(CarbonInterval::seconds(NexusWorkerOptions::PRE_CANCEL_TIMER_SECONDS));
        $scope->cancel();

        $outcome = 'unexpected-no-failure';
        try {
            Workflow::await($combined);
        } catch (NexusOperationFailure $e) {
            $outcome = $e->getPrevious() instanceof CanceledFailure
                ? 'cancelled'
                : 'unexpected-cause:' . ($e->getPrevious()?->getMessage() ?? 'null');
        } catch (CanceledFailure) {
            $outcome = 'cancelled';
        }

        foreach ($promises as $promise) {
            try {
                Workflow::await($promise);
            } catch (\Throwable) {
            }
        }

        return $outcome;
    }
}
