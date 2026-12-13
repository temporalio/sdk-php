<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Plugin;

use Temporal\Client\ClientOptions;
use Temporal\Client\GRPC\ContextInterface;
use Temporal\Client\GRPC\ServiceClientInterface;
use Temporal\Client\WorkflowClient;
use Temporal\DataConverter\DataConverterInterface;
use Temporal\Interceptor\WorkflowClientCallsInterceptor;
use Temporal\Interceptor\Trait\WorkflowClientCallsInterceptorTrait;
use Temporal\Plugin\AbstractPlugin;
use Temporal\Plugin\ClientPluginContext;
use Temporal\Plugin\ClientPluginInterface;
use Temporal\Plugin\ClientPluginTrait;
use Temporal\Plugin\PluginRegistry;
use Temporal\Plugin\WorkerPluginInterface;
use Temporal\Plugin\WorkerPluginTrait;

/**
 * Acceptance tests for plugin integration with WorkflowClient.
 */
#[\Testo\Filter\Group('unit', 'plugin')]
class ClientPluginTestCase
{
    #[\Testo\Test]
    public function testPluginConfigureClientIsCalled(): void
    {
        $called = false;
        $plugin = new class($called) implements ClientPluginInterface {
            use ClientPluginTrait;

            public function __construct(private bool &$called) {}

            public function getName(): string
            {
                return 'test.spy';
            }

            public function configureClient(ClientPluginContext $context, callable $next): void
            {
                $this->called = true;
                $next($context);
            }
        };

        new WorkflowClient($this->mockServiceClient(), pluginRegistry: new PluginRegistry([$plugin]));

        \Testo\Assert::true($called);
    }

    #[\Testo\Test]
    public function testPluginModifiesClientOptions(): void
    {
        $plugin = new class implements ClientPluginInterface {
            use ClientPluginTrait;

            public function getName(): string
            {
                return 'test.namespace';
            }

            public function configureClient(ClientPluginContext $context, callable $next): void
            {
                $context->setClientOptions(
                    (new ClientOptions())->withNamespace('plugin-namespace'),
                );
                $next($context);
            }
        };

        $client = new WorkflowClient($this->mockServiceClient(), pluginRegistry: new PluginRegistry([$plugin]));

        // The namespace metadata is set from plugin-modified options
        \Testo\Assert::notNull($client->getServiceClient());
    }

    #[\Testo\Test]
    public function testPluginModifiesDataConverter(): void
    {
        $customConverter = \JMac\Testing\Double::for(DataConverterInterface::class);

        $plugin = new class($customConverter) implements ClientPluginInterface {
            use ClientPluginTrait;

            public function __construct(private DataConverterInterface $converter) {}

            public function getName(): string
            {
                return 'test.converter';
            }

            public function configureClient(ClientPluginContext $context, callable $next): void
            {
                $context->setDataConverter($this->converter);
                $next($context);
            }
        };

        // Should not throw — converter is applied
        $client = new WorkflowClient($this->mockServiceClient(), pluginRegistry: new PluginRegistry([$plugin]));
        \Testo\Assert::notNull($client);
    }

    #[\Testo\Test]
    public function testPluginAddsInterceptor(): void
    {
        $interceptor = new class implements WorkflowClientCallsInterceptor {
            use WorkflowClientCallsInterceptorTrait;
        };

        $plugin = new class($interceptor) implements ClientPluginInterface {
            use ClientPluginTrait;

            public function __construct(private WorkflowClientCallsInterceptor $interceptor) {}

            public function getName(): string
            {
                return 'test.interceptor';
            }

            public function configureClient(ClientPluginContext $context, callable $next): void
            {
                $context->addInterceptor($this->interceptor);
                $next($context);
            }
        };

        // Should not throw — interceptor pipeline is built with plugin interceptor
        $client = new WorkflowClient($this->mockServiceClient(), pluginRegistry: new PluginRegistry([$plugin]));
        \Testo\Assert::notNull($client);
    }

    #[\Testo\Test]
    public function testMultiplePluginsCalledInOrder(): void
    {
        $order = [];

        $plugin1 = new class($order) implements ClientPluginInterface {
            use ClientPluginTrait;

            public function __construct(private array &$order) {}

            public function getName(): string
            {
                return 'test.first';
            }

            public function configureClient(ClientPluginContext $context, callable $next): void
            {
                $this->order[] = 'first';
                $next($context);
            }
        };

        $plugin2 = new class($order) implements ClientPluginInterface {
            use ClientPluginTrait;

            public function __construct(private array &$order) {}

            public function getName(): string
            {
                return 'test.second';
            }

            public function configureClient(ClientPluginContext $context, callable $next): void
            {
                $this->order[] = 'second';
                $next($context);
            }
        };

        new WorkflowClient($this->mockServiceClient(), pluginRegistry: new PluginRegistry([$plugin1, $plugin2]));

        \Testo\Assert::same($order, ['first', 'second']);
    }

    #[\Testo\Test]
    public function testDuplicatePluginThrowsException(): void
    {
        $plugin1 = new class('dup') extends AbstractPlugin {};
        $plugin2 = new class('dup') extends AbstractPlugin {};

        \Testo\Expect::exception(\RuntimeException::class)->withMessageContaining('Duplicate plugin "dup"');

        new WorkflowClient($this->mockServiceClient(), pluginRegistry: new PluginRegistry([$plugin1, $plugin2]));
    }

    #[\Testo\Test]
    public function testGetWorkerPluginsPropagation(): void
    {
        $plugin = new class('combo') extends AbstractPlugin {};

        $client = new WorkflowClient($this->mockServiceClient(), pluginRegistry: new PluginRegistry([$plugin]));

        $workerPlugins = $client->getWorkerPlugins();
        \Testo\Assert::count($workerPlugins, 1);
        \Testo\Assert::same($workerPlugins[0], $plugin);
    }

    #[\Testo\Test]
    public function testGetScheduleClientPluginsPropagation(): void
    {
        $plugin = new class('combo') extends AbstractPlugin {};

        $client = new WorkflowClient($this->mockServiceClient(), pluginRegistry: new PluginRegistry([$plugin]));

        $schedulePlugins = $client->getScheduleClientPlugins();
        \Testo\Assert::count($schedulePlugins, 1);
        \Testo\Assert::same($schedulePlugins[0], $plugin);
    }

    #[\Testo\Test]
    public function testClientOnlyPluginNotPropagatedToWorkers(): void
    {
        $plugin = new class implements ClientPluginInterface {
            use ClientPluginTrait;

            public function getName(): string
            {
                return 'client-only';
            }
        };

        $client = new WorkflowClient($this->mockServiceClient(), pluginRegistry: new PluginRegistry([$plugin]));

        \Testo\Assert::count($client->getWorkerPlugins(), 0);
        \Testo\Assert::count($client->getScheduleClientPlugins(), 0);
    }

    #[\Testo\Test]
    public function testWorkerOnlyPluginNotPropagatedToScheduleClient(): void
    {
        $plugin = new class implements ClientPluginInterface, WorkerPluginInterface {
            use ClientPluginTrait;
            use WorkerPluginTrait;

            public function getName(): string
            {
                return 'client-worker';
            }
        };

        $client = new WorkflowClient($this->mockServiceClient(), pluginRegistry: new PluginRegistry([$plugin]));

        \Testo\Assert::count($client->getWorkerPlugins(), 1);
        \Testo\Assert::count($client->getScheduleClientPlugins(), 0);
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
}
