<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Worker;

use Temporal\Client\GRPC\ServiceClientInterface;
use Temporal\Client\WorkflowClient;
use Temporal\Nexus\Attribute\Operation;
use Temporal\Nexus\Attribute\Service;
use Temporal\Nexus\Attribute\ServiceHandler;
use Temporal\Tests\Unit\AbstractUnit;
use Temporal\WorkerFactory;

#[Service]
interface RegistrationService
{
    #[Operation]
    public function greet(string $name): string;
}

#[ServiceHandler(RegistrationService::class)]
class RegistrationServiceImpl
{
    public function greet(string $name): string
    {
        return "Hello, {$name}!";
    }
}

final class NexusServiceRegistrationTestCase extends AbstractUnit
{
    public function testServiceIsRegisteredWithClient(): void
    {
        $client = WorkflowClient::create($this->createStub(ServiceClientInterface::class));
        $worker = WorkerFactory::create(client: $client)->newWorker();

        $worker->registerNexusServiceImplementation(new RegistrationServiceImpl());

        self::assertCount(1, $worker->getNexusServices());
    }

    public function testServiceWithoutClientThrows(): void
    {
        $worker = WorkerFactory::create()->newWorker();

        $message = null;
        try {
            $worker->registerNexusServiceImplementation(new RegistrationServiceImpl());
        } catch (\LogicException $e) {
            $message = $e->getMessage();
        }

        self::assertSame(
            'Nexus services require a WorkflowClient. Pass it to the worker factory: WorkerFactory::create(client: $workflowClient).',
            $message,
        );
    }
}
