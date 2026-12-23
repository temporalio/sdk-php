<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Nexus\AsyncCancelTypes;

use Carbon\CarbonInterval;
use PHPUnit\Framework\Attributes\Test;
use React\Promise\PromiseInterface;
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
use Temporal\Tests\Acceptance\App\Attribute\Worker;
use Temporal\Tests\Acceptance\App\Runtime\State;
use Temporal\Tests\Acceptance\App\TestCase;
use Temporal\Tests\Acceptance\Extra\Nexus\NexusEndpoints;
use Temporal\Tests\Acceptance\Extra\Nexus\NexusHistoryAssertions;
use Temporal\Tests\Acceptance\Extra\Nexus\NexusWorkerOptions;
use Temporal\Workflow;
use Temporal\Workflow\NexusOperationCancellationType;
use Temporal\Workflow\NexusOperationHandle;
use Temporal\Workflow\NexusOperationOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[Worker(options: [NexusWorkerOptions::class, 'default'])]
class AsyncCancelTypesTest extends TestCase
{
    use NexusHistoryAssertions;

    #[Test]
    public function tryCancel(State $state, WorkflowClientInterface $client, NexusEndpoints $endpoints): void
    {
        $stub = $this->runCancelScenario($state, $client, $endpoints, 'try-cancel');
        self::assertSame('ok', $stub->getResult('string'));
    }

    #[Test]
    public function waitRequested(State $state, WorkflowClientInterface $client, NexusEndpoints $endpoints): void
    {
        $stub = $this->runCancelScenario($state, $client, $endpoints, 'wait-requested');
        self::assertSame('ok', $stub->getResult('string'));

        $history = $client->getWorkflowHistory($stub->getExecution())->getHistory();
        self::assertSame(1, self::countEvents($history, EventType::EVENT_TYPE_NEXUS_OPERATION_CANCEL_REQUESTED));
    }

    #[Test]
    public function waitCompleted(State $state, WorkflowClientInterface $client, NexusEndpoints $endpoints): void
    {
        $stub = $this->runCancelScenario($state, $client, $endpoints, 'wait-completed');
        self::assertSame('cancelled:payload', $stub->getResult('string'));
    }

    #[Test]
    public function unspecifiedDefaultsToWaitCompleted(
        State $state,
        WorkflowClientInterface $client,
        NexusEndpoints $endpoints,
    ): void {
        $stub = $this->runCancelScenario($state, $client, $endpoints, 'unspecified');
        self::assertSame('cancelled:payload', $stub->getResult('string'));
    }

    #[Test]
    public function abandonResumesCallerImmediatelyWithoutWireCancel(
        State $state,
        WorkflowClientInterface $client,
        NexusEndpoints $endpoints,
    ): void {
        $stub = $this->runCancelScenario($state, $client, $endpoints, 'abandon');
        self::assertSame('ok', $stub->getResult('string'));

        $history = $client->getWorkflowHistory($stub->getExecution())->getHistory();
        self::assertSame(0, self::countEvents($history, EventType::EVENT_TYPE_NEXUS_OPERATION_CANCEL_REQUESTED));
    }

    #[Test]
    public function cancelBeforeSentResumesCallerWithoutScheduling(
        State $state,
        WorkflowClientInterface $client,
        NexusEndpoints $endpoints,
    ): void {
        $stub = $this->runCancelScenario($state, $client, $endpoints, 'cancel-before-sent');
        self::assertSame('ok', $stub->getResult('string'));

        $history = $client->getWorkflowHistory($stub->getExecution())->getHistory();
        self::assertSame(0, self::countEvents($history, EventType::EVENT_TYPE_NEXUS_OPERATION_SCHEDULED));
    }

    private function runCancelScenario(
        State $state,
        WorkflowClientInterface $client,
        NexusEndpoints $endpoints,
        string $scenario,
    ): WorkflowStubInterface {
        $endpoint = $endpoints->register($state->namespace, __NAMESPACE__, 'nexus-cancel-' . $scenario);

        $stub = $client->newUntypedWorkflowStub(
            'Extra_Nexus_AsyncCancelTypes_Caller',
            WorkflowOptions::new()
                ->withTaskQueue(__NAMESPACE__)
                ->withWorkflowExecutionTimeout(CarbonInterval::seconds(20)),
        );

        $client->start($stub, $endpoint->name, $scenario);

        return $stub;
    }
}

#[Service(name: 'CancelTypesService')]
interface CancelTypesService
{
    #[Operation]
    public function longRunning(string $input): string;
}

#[ServiceHandler(CancelTypesService::class)]
class CancelTypesServiceHandler
{
    public function longRunning(NexusClient $client, string $input): OperationStartResult
    {
        return $client->startWorkflow(
            LongRunningHandlerWorkflow::class,
            WorkflowOptions::new()->withWorkflowId(Nexus::getStartDetails()->requestId),
            $input,
        );
    }
}

#[WorkflowInterface]
class LongRunningHandlerWorkflow
{
    #[WorkflowMethod(name: 'Extra_Nexus_AsyncCancelTypes_LongHandler')]
    public function handle(string $input): string
    {
        try {
            Workflow::timer(CarbonInterval::seconds(30));
            return "completed:{$input}";
        } catch (CanceledFailure) {
            return "cancelled:{$input}";
        }
    }
}

#[Service(name: 'AbandonService')]
interface AbandonService
{
    #[Operation]
    public function run(string $input): string;
}

#[ServiceHandler(AbandonService::class)]
class AbandonServiceHandler
{
    public function run(NexusClient $client, string $input): OperationStartResult
    {
        return $client->startWorkflow(
            AbandonHandlerWorkflow::class,
            WorkflowOptions::new()->withWorkflowId(Nexus::getStartDetails()->requestId),
            $input,
        );
    }
}

#[WorkflowInterface]
class AbandonHandlerWorkflow
{
    #[WorkflowMethod(name: 'Extra_Nexus_AsyncCancelTypes_AbandonHandler')]
    public function handle(string $input): string
    {
        Workflow::timer(CarbonInterval::seconds(5));
        return "completed:{$input}";
    }
}

#[WorkflowInterface]
class CancelTypesCallerWorkflow
{
    #[WorkflowMethod(name: 'Extra_Nexus_AsyncCancelTypes_Caller')]
    public function run(string $endpoint, string $scenario): string
    {
        [$cancelType, $service, $operation] = $this->resolveScenario($scenario);

        $stub = Workflow::newUntypedNexusServiceStub(
            NexusOperationOptions::new()
                ->withEndpoint($endpoint)
                ->withService($service)
                ->withScheduleToCloseTimeout(CarbonInterval::seconds(15))
                ->withCancellationType($cancelType),
        );

        $started = null;
        $scope = Workflow::async(static function () use ($stub, $operation, &$started): void {
            $started = $stub->startAsync($operation, ['payload'], 'string');
        });
        $result = $started->then(
            static fn(NexusOperationHandle $handle): PromiseInterface => $handle->getResultAsync(),
        );

        if ($scenario !== 'cancel-before-sent') {
            Workflow::await($started);
            Workflow::timer(CarbonInterval::seconds(NexusWorkerOptions::PRE_CANCEL_TIMER_SECONDS));
        }
        $scope->cancel();

        try {
            return Workflow::await($result);
        } catch (NexusOperationFailure $e) {
            $cause = $e->getPrevious();
            if (!$cause instanceof CanceledFailure) {
                $causeName = $cause === null ? 'null' : $cause::class;
                return "wrong-cause:{$causeName}";
            }
            if ($scenario === 'abandon') {
                Workflow::timer(CarbonInterval::seconds(8));
            }
            return 'ok';
        }
    }

    /**
     * @return array{NexusOperationCancellationType, non-empty-string, non-empty-string}
     */
    private function resolveScenario(string $scenario): array
    {
        return match ($scenario) {
            'try-cancel', 'cancel-before-sent' => [
                NexusOperationCancellationType::TryCancel,
                'CancelTypesService',
                'longRunning',
            ],
            'wait-requested' => [
                NexusOperationCancellationType::WaitRequested,
                'CancelTypesService',
                'longRunning',
            ],
            'wait-completed' => [
                NexusOperationCancellationType::WaitCompleted,
                'CancelTypesService',
                'longRunning',
            ],
            'unspecified' => [
                NexusOperationCancellationType::Unspecified,
                'CancelTypesService',
                'longRunning',
            ],
            'abandon' => [
                NexusOperationCancellationType::Abandon,
                'AbandonService',
                'run',
            ],
        };
    }
}
