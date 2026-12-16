<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Worker;

use PHPUnit\Framework\Attributes\DataProvider;
use Temporal\Client\WorkflowOptions;
use Temporal\Nexus\Attribute\Operation;
use Temporal\Nexus\Attribute\Service;
use Temporal\Nexus\Attribute\ServiceHandler;
use Temporal\Nexus\Handler\OperationCancelDetails;
use Temporal\Nexus\Handler\OperationContext;
use Temporal\Nexus\Handler\OperationHandlerInterface;
use Temporal\Nexus\Handler\OperationStartDetails;
use Temporal\Nexus\Handler\OperationStartResult;
use Temporal\Nexus\NexusClient;
use Temporal\Nexus\OperationInfo;
use Temporal\Nexus\OperationState;
use Temporal\Tests\Unit\AbstractUnit;
use Temporal\WorkerFactory;

#[Service]
interface GuardSyncOnlyService
{
    #[Operation]
    public function greet(string $name): string;
}

#[ServiceHandler(GuardSyncOnlyService::class)]
class GuardSyncOnlyServiceImpl implements GuardSyncOnlyService
{
    public function greet(string $name): string
    {
        return "Hello, {$name}!";
    }
}

#[Service]
interface GuardAsyncService
{
    #[Operation]
    public function runAsync(string $input): string;
}

#[ServiceHandler(GuardAsyncService::class)]
class GuardAsyncServiceImpl
{
    public function runAsync(NexusClient $client, string $input): OperationStartResult
    {
        return $client->startWorkflow(
            self::class,
            WorkflowOptions::new()->withWorkflowId('guard'),
        );
    }
}

#[Service]
interface GuardManualService
{
    #[Operation]
    public function manualOp(string $input): string;
}

final class GuardManualHandler implements OperationHandlerInterface
{
    public function start(
        OperationContext $context,
        OperationStartDetails $details,
        mixed $param,
    ): OperationStartResult {
        return OperationStartResult::async(new OperationInfo('guard-token', OperationState::Running));
    }

    public function cancel(
        OperationContext $context,
        OperationCancelDetails $details,
    ): void {}
}

#[ServiceHandler(GuardManualService::class)]
class GuardManualServiceImpl
{
    public function manualOp(): GuardManualHandler
    {
        return new GuardManualHandler();
    }
}

final class NexusRegistrationGuardTestCase extends AbstractUnit
{
    public static function servicesWithoutClusterAccess(): iterable
    {
        yield 'sync operations only' => [new GuardSyncOnlyServiceImpl()];
        yield 'async operation with handler factory' => [new GuardManualServiceImpl()];
    }

    #[DataProvider('servicesWithoutClusterAccess')]
    public function testServiceWithoutClusterAccessIsAllowedWithoutClient(object $service): void
    {
        $worker = WorkerFactory::create()->newWorker();

        $worker->registerNexusServiceImplementation($service);

        self::assertCount(1, $worker->getNexusServices());
    }

    public function testAsyncServiceWithoutClientThrows(): void
    {
        $worker = WorkerFactory::create()->newWorker();

        $this->expectException(\LogicException::class);
        $this->expectExceptionMessage(
            'Nexus service ' . GuardAsyncServiceImpl::class . ' starts workflows in operation "runAsync", which needs cluster access. '
            . 'Pass a WorkflowClient to the worker: WorkerFactory::create(client: $workflowClient).',
        );

        $worker->registerNexusServiceImplementation(new GuardAsyncServiceImpl());
    }
}
