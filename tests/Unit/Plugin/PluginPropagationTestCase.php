<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Plugin;

use Temporal\Client\GRPC\ContextInterface;
use Temporal\Client\GRPC\ServiceClientInterface;
use Temporal\Client\WorkflowClient;
use Temporal\DataConverter\DataConverter;
use Temporal\Plugin\AbstractPlugin;
use Temporal\Plugin\ClientPluginContext;
use Temporal\Plugin\ClientPluginInterface;
use Temporal\Plugin\ClientPluginTrait;
use Temporal\Plugin\PluginInterface;
use Temporal\Plugin\PluginRegistry;
use Temporal\Plugin\ScheduleClientPluginContext;
use Temporal\Plugin\ScheduleClientPluginInterface;
use Temporal\Plugin\ScheduleClientPluginTrait;
use Temporal\Plugin\WorkerFactoryPluginContext;
use Temporal\Plugin\WorkerPluginContext;
use Temporal\Plugin\WorkerPluginInterface;
use Temporal\Plugin\WorkerPluginTrait;
use Temporal\Worker\WorkerInterface;
use Temporal\Worker\Transport\RPCConnectionInterface;
use Temporal\WorkerFactory;

/**
 * Tests plugin propagation across SDK components:
 * WorkflowClient → WorkerFactory (via getWorkerPlugins)
 * WorkflowClient → ScheduleClient (via getScheduleClientPlugins)
 */
#[\Testo\Filter\Group('unit', 'plugin')]
class PluginPropagationTestCase
{
    #[\Testo\Test]
    public function testPluginPropagatesFromClientToWorkerFactory(): void
    {
        $order = [];

        $plugin = new class($order) extends AbstractPlugin {
            public function __construct(private array &$order)
            {
                parent::__construct('test.propagation');
            }

            public function configureClient(ClientPluginContext $context, callable $next): void
            {
                $this->order[] = 'configureClient';
                $next($context);
            }

            public function configureWorkerFactory(WorkerFactoryPluginContext $context, callable $next): void
            {
                $this->order[] = 'configureWorkerFactory';
                $next($context);
            }

            public function configureWorker(WorkerPluginContext $context, callable $next): void
            {
                $this->order[] = 'configureWorker';
                $next($context);
            }

            public function initializeWorker(WorkerInterface $worker, callable $next): void
            {
                $this->order[] = 'initializeWorker';
                $next($worker);
            }
        };

        $client = new WorkflowClient($this->mockServiceClient(), pluginRegistry: new PluginRegistry([$plugin]));

        \Testo\Assert::same($order, ['configureClient']);

        $factory = new WorkerFactory(
            DataConverter::createDefault(),
            $this->mockRpc(),
            client: $client,
        );

        \Testo\Assert::same($order, ['configureClient', 'configureWorkerFactory']);

        $factory->newWorker('test-queue');

        \Testo\Assert::same($order, [
            'configureClient',
            'configureWorkerFactory',
            'configureWorker',
            'initializeWorker',
        ]);
    }

    #[\Testo\Test]
    public function testPluginFromClientMergesWithFactoryPlugins(): void
    {
        $order = [];

        $clientPlugin = new class($order) extends AbstractPlugin {
            public function __construct(private array &$order)
            {
                parent::__construct('test.from-client');
            }

            public function configureWorker(WorkerPluginContext $context, callable $next): void
            {
                $this->order[] = 'from-client';
                $next($context);
            }
        };

        $factoryPlugin = new class($order) implements WorkerPluginInterface {
            use WorkerPluginTrait;

            public function __construct(private array &$order) {}

            public function getName(): string
            {
                return 'test.from-factory';
            }

            public function configureWorker(WorkerPluginContext $context, callable $next): void
            {
                $this->order[] = 'from-factory';
                $next($context);
            }
        };

        $client = new WorkflowClient($this->mockServiceClient(), pluginRegistry: new PluginRegistry([$clientPlugin]));

        $factory = new WorkerFactory(
            DataConverter::createDefault(),
            $this->mockRpc(),
            pluginRegistry: new PluginRegistry([$factoryPlugin]),
            client: $client,
        );
        $factory->newWorker();

        \Testo\Assert::same($order, ['from-client', 'from-factory']);
    }

    #[\Testo\Test]
    public function testDuplicateAcrossClientAndFactoryThrows(): void
    {
        $clientPlugin = new class('shared-name') extends AbstractPlugin {};

        $factoryPlugin = new class implements WorkerPluginInterface {
            use WorkerPluginTrait;

            public function getName(): string
            {
                return 'shared-name';
            }
        };

        $client = new WorkflowClient($this->mockServiceClient(), pluginRegistry: new PluginRegistry([$clientPlugin]));

        \Testo\Expect::exception(\RuntimeException::class)->withMessageContaining('Duplicate plugin "shared-name"');

        new WorkerFactory(
            DataConverter::createDefault(),
            $this->mockRpc(),
            pluginRegistry: new PluginRegistry([$factoryPlugin]),
            client: $client,
        );
    }

    #[\Testo\Test]
    public function testClientOnlyPluginNotPropagatedToFactory(): void
    {
        $factoryConfigureCalled = false;

        $plugin = new class($factoryConfigureCalled) implements ClientPluginInterface {
            use ClientPluginTrait;

            public function __construct(private bool &$called) {}

            public function getName(): string
            {
                return 'test.client-only';
            }
        };

        $client = new WorkflowClient($this->mockServiceClient(), pluginRegistry: new PluginRegistry([$plugin]));

        // Client-only plugin should NOT appear in getWorkerPlugins
        \Testo\Assert::count($client->getWorkerPlugins(), 0);

        // Factory should work fine without this plugin
        $factory = new WorkerFactory(
            DataConverter::createDefault(),
            $this->mockRpc(),
            client: $client,
        );
        $factory->newWorker();

        \Testo\Assert::count($factory->getPluginRegistry()->getPlugins(PluginInterface::class), 0);
    }

    #[\Testo\Test]
    public function testScheduleClientPluginPropagation(): void
    {
        $called = false;

        $plugin = new class($called) implements ClientPluginInterface, ScheduleClientPluginInterface {
            use ClientPluginTrait;
            use ScheduleClientPluginTrait;

            public function __construct(private bool &$called) {}

            public function getName(): string
            {
                return 'test.schedule-combo';
            }

            public function configureScheduleClient(ScheduleClientPluginContext $context, callable $next): void
            {
                $this->called = true;
                $next($context);
            }
        };

        $client = new WorkflowClient($this->mockServiceClient(), pluginRegistry: new PluginRegistry([$plugin]));

        $schedulePlugins = $client->getScheduleClientPlugins();
        \Testo\Assert::count($schedulePlugins, 1);
        \Testo\Assert::same($schedulePlugins[0], $plugin);
    }

    private function mockServiceClient(): ServiceClientInterface
    {
        $context = \JMac\Testing\Double::for(ContextInterface::class);
        $context->allows('getMetadata')->returns([]);
        $context->allows('withMetadata')->returns($context);

        $client = \JMac\Testing\Double::for(ServiceClientInterface::class);
        $client->allows('getContext')->returns($context);
        $client->allows('withContext')->returns($client);

        return $client;
    }

    private function mockRpc(): RPCConnectionInterface
    {
        return \JMac\Testing\Double::for(RPCConnectionInterface::class);
    }
}
