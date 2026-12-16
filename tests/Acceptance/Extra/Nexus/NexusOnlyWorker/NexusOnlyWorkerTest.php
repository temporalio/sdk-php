<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Nexus\NexusOnlyWorker;

use Google\Protobuf\Duration;
use PHPUnit\Framework\Attributes\Test;
use Temporal\Api\Enums\V1\NexusOperationWaitStage;
use Temporal\Api\Workflowservice\V1\PollNexusOperationExecutionRequest;
use Temporal\Api\Workflowservice\V1\StartNexusOperationExecutionRequest;
use Temporal\Client\GRPC\ServiceClientInterface;
use Temporal\DataConverter\DataConverter;
use Temporal\Nexus\Attribute\Operation;
use Temporal\Nexus\Attribute\Service;
use Temporal\Nexus\Attribute\ServiceHandler;
use Temporal\Tests\Acceptance\App\Attribute\Worker;
use Temporal\Tests\Acceptance\App\Runtime\State;
use Temporal\Tests\Acceptance\App\TestCase;
use Temporal\Tests\Acceptance\Extra\Nexus\NexusEndpoints;
use Temporal\Worker\WorkerOptions;

#[Worker(options: [NexusOnlyWorkerTest::class, 'workerOptions'])]
class NexusOnlyWorkerTest extends TestCase
{
    public static function workerOptions(): WorkerOptions
    {
        return WorkerOptions::new()
            ->withDisableWorkflowWorker()
            ->withLocalActivityWorkerOnly();
    }

    #[Test]
    public function servesAnOperationWithoutWorkflowAndActivityWorkers(
        State $state,
        ServiceClientInterface $client,
        NexusEndpoints $endpoints,
    ): void {
        $endpoint = $endpoints->register($state->namespace, __NAMESPACE__, 'nexus-only-worker');
        $converter = DataConverter::createDefault();
        $id = \bin2hex(\random_bytes(16));
        $started = $client->StartNexusOperationExecution(
            (new StartNexusOperationExecutionRequest())
                ->setNamespace($state->namespace)
                ->setIdentity('nexus-only-worker')
                ->setRequestId($id)
                ->setOperationId($id)
                ->setEndpoint($endpoint->name)
                ->setService('NexusOnlyService')
                ->setOperation('greet')
                ->setScheduleToCloseTimeout((new Duration())->setSeconds(20))
                ->setInput($converter->toPayload('world')),
        );

        $response = $client->PollNexusOperationExecution(
            (new PollNexusOperationExecutionRequest())
                ->setNamespace($state->namespace)
                ->setOperationId($id)
                ->setRunId($started->getRunId())
                ->setWaitStage(NexusOperationWaitStage::NEXUS_OPERATION_WAIT_STAGE_CLOSED),
        );

        self::assertSame('result', $response->getOutcome());
        self::assertSame('Hello, world!', $converter->fromPayload($response->getResult(), 'string'));
    }
}

#[Service(name: 'NexusOnlyService')]
interface NexusOnlyService
{
    #[Operation]
    public function greet(string $name): string;
}

#[ServiceHandler(NexusOnlyService::class)]
final class NexusOnlyServiceHandler implements NexusOnlyService
{
    public function greet(string $name): string
    {
        return "Hello, {$name}!";
    }
}
