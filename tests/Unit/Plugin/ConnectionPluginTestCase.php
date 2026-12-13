<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Plugin;

use Temporal\Client\GRPC\ContextInterface;
use Temporal\Client\GRPC\ServiceClientInterface;
use Temporal\Client\ScheduleClient;
use Temporal\Client\WorkflowClient;
use Temporal\Plugin\AbstractPlugin;
use Temporal\Plugin\ClientPluginContext;
use Temporal\Plugin\ClientPluginInterface;
use Temporal\Plugin\ClientPluginTrait;
use Temporal\Plugin\ConnectionPluginInterface;
use Temporal\Plugin\ConnectionPluginTrait;
use Temporal\Plugin\PluginRegistry;
use Temporal\Plugin\ScheduleClientPluginInterface;
use Temporal\Plugin\ScheduleClientPluginTrait;

/**
 * Tests for ConnectionPluginInterface integration with WorkflowClient and ScheduleClient.
 */
#[\Testo\Filter\Group('unit', 'plugin')]
class ConnectionPluginTestCase
{
    #[\Testo\Test]
    public function testConfigureServiceClientCalledFromWorkflowClient(): void
    {
        $called = false;
        $plugin = new class($called) implements ConnectionPluginInterface, ClientPluginInterface {
            use ConnectionPluginTrait;
            use ClientPluginTrait;

            public function __construct(private bool &$called) {}

            public function getName(): string
            {
                return 'test.connection';
            }

            public function configureServiceClient(ServiceClientInterface $serviceClient, callable $next): ServiceClientInterface
            {
                $this->called = true;
                return $next($serviceClient);
            }
        };

        new WorkflowClient($this->mockServiceClient(), pluginRegistry: new PluginRegistry([$plugin]));

        \Testo\Assert::true($called);
    }

    #[\Testo\Test]
    public function testConfigureServiceClientCalledFromScheduleClient(): void
    {
        $called = false;
        $plugin = new class($called) implements ConnectionPluginInterface, ScheduleClientPluginInterface {
            use ConnectionPluginTrait;
            use ScheduleClientPluginTrait;

            public function __construct(private bool &$called) {}

            public function getName(): string
            {
                return 'test.connection';
            }

            public function configureServiceClient(ServiceClientInterface $serviceClient, callable $next): ServiceClientInterface
            {
                $this->called = true;
                return $next($serviceClient);
            }
        };

        new ScheduleClient($this->mockServiceClient(), pluginRegistry: new PluginRegistry([$plugin]));

        \Testo\Assert::true($called);
    }

    #[\Testo\Test]
    public function testPluginModifiesServiceClientViaWithAuthKey(): void
    {
        $authedClient = $this->mockServiceClient();

        $originalClient = \JMac\Testing\Double::for(ServiceClientInterface::class);
        $originalClient->allows('withAuthKey')->returns($authedClient);
        // Allow context calls for the client constructor
        $context = \JMac\Testing\Double::for(ContextInterface::class);
        $context->allows('getMetadata')->returns([]);
        $context->allows('withMetadata')->returns($context);
        $originalClient->allows('getContext')->returns($context);
        $originalClient->allows('withContext')->returns($originalClient);

        $plugin = new class implements ConnectionPluginInterface, ClientPluginInterface {
            use ConnectionPluginTrait;
            use ClientPluginTrait;

            public function getName(): string
            {
                return 'test.auth';
            }

            public function configureServiceClient(ServiceClientInterface $serviceClient, callable $next): ServiceClientInterface
            {
                return $next(
                    $serviceClient->withAuthKey('my-api-key'),
                );
            }
        };

        $client = new WorkflowClient($originalClient, pluginRegistry: new PluginRegistry([$plugin]));

        // The service client should be the authed version
        \Testo\Assert::same($client->getServiceClient(), $authedClient);
    }

    #[\Testo\Test]
    public function testPluginAddsMetadataViaContext(): void
    {
        $metadataSet = null;

        $context = \JMac\Testing\Double::for(ContextInterface::class);
        $context->allows('getMetadata')->returns([]);
        $context->allows('withMetadata')->resolves(static function (array $metadata) use ($context, &$metadataSet) {
            $metadataSet = $metadata;
            return $context;
        });

        $serviceClient = \JMac\Testing\Double::for(ServiceClientInterface::class);
        $serviceClient->allows('getContext')->returns($context);
        $serviceClient->allows('withContext')->returns($serviceClient);

        $plugin = new class implements ConnectionPluginInterface, ClientPluginInterface {
            use ConnectionPluginTrait;
            use ClientPluginTrait;

            public function getName(): string
            {
                return 'test.metadata';
            }

            public function configureServiceClient(ServiceClientInterface $serviceClient, callable $next): ServiceClientInterface
            {
                $ctx = $serviceClient->getContext();
                return $next(
                    $serviceClient->withContext(
                        $ctx->withMetadata(['x-custom-header' => ['value']] + $ctx->getMetadata()),
                    ),
                );
            }
        };

        new WorkflowClient($serviceClient, pluginRegistry: new PluginRegistry([$plugin]));

        // Metadata should have been set (by plugin and then by WorkflowClient for namespace)
        \Testo\Assert::notNull($metadataSet);
    }

    #[\Testo\Test]
    public function testMultipleConnectionPluginsCalledInOrder(): void
    {
        $order = [];

        $plugin1 = new class($order) implements ConnectionPluginInterface, ClientPluginInterface {
            use ConnectionPluginTrait;
            use ClientPluginTrait;

            public function __construct(private array &$order) {}

            public function getName(): string
            {
                return 'test.first';
            }

            public function configureServiceClient(ServiceClientInterface $serviceClient, callable $next): ServiceClientInterface
            {
                $this->order[] = 'first';
                return $next($serviceClient);
            }
        };

        $plugin2 = new class($order) implements ConnectionPluginInterface, ClientPluginInterface {
            use ConnectionPluginTrait;
            use ClientPluginTrait;

            public function __construct(private array &$order) {}

            public function getName(): string
            {
                return 'test.second';
            }

            public function configureServiceClient(ServiceClientInterface $serviceClient, callable $next): ServiceClientInterface
            {
                $this->order[] = 'second';
                return $next($serviceClient);
            }
        };

        new WorkflowClient($this->mockServiceClient(), pluginRegistry: new PluginRegistry([$plugin1, $plugin2]));

        \Testo\Assert::same($order, ['first', 'second']);
    }

    #[\Testo\Test]
    public function testConnectionPluginRunsBeforeClientPlugin(): void
    {
        $order = [];

        $plugin = new class($order) implements ConnectionPluginInterface, ClientPluginInterface {
            use ConnectionPluginTrait;
            use ClientPluginTrait;

            public function __construct(private array &$order) {}

            public function getName(): string
            {
                return 'test.order';
            }

            public function configureServiceClient(ServiceClientInterface $serviceClient, callable $next): ServiceClientInterface
            {
                $this->order[] = 'connection';
                return $next($serviceClient);
            }

            public function configureClient(ClientPluginContext $context, callable $next): void
            {
                $this->order[] = 'client';
                $next($context);
            }
        };

        new WorkflowClient($this->mockServiceClient(), pluginRegistry: new PluginRegistry([$plugin]));

        \Testo\Assert::same($order, ['connection', 'client']);
    }

    #[\Testo\Test]
    public function testDefaultTraitIsNoOp(): void
    {
        $plugin = new class('test.noop') extends AbstractPlugin {};

        // Should not throw — all trait methods are no-ops
        $client = new WorkflowClient($this->mockServiceClient(), pluginRegistry: new PluginRegistry([$plugin]));
        \Testo\Assert::notNull($client);
    }

    #[\Testo\Test]
    public function testAbstractPluginWorksWithConnectionPlugin(): void
    {
        $called = false;

        $plugin = new class($called) extends AbstractPlugin {
            private bool $ref;

            public function __construct(bool &$called)
            {
                parent::__construct('test.abstract');
                $this->ref = &$called;
            }

            public function configureServiceClient(ServiceClientInterface $serviceClient, callable $next): ServiceClientInterface
            {
                $this->ref = true;
                return $next($serviceClient);
            }
        };

        new WorkflowClient($this->mockServiceClient(), pluginRegistry: new PluginRegistry([$plugin]));

        \Testo\Assert::true($called);
    }

    #[\Testo\Test]
    public function testConnectionOnlyPluginNotRegisteredAsClientPlugin(): void
    {
        // A plugin implementing only ConnectionPluginInterface
        // should still work when passed to WorkflowClient
        $called = false;
        $plugin = new class($called) implements ConnectionPluginInterface {
            use ConnectionPluginTrait;

            public function __construct(private bool &$called) {}

            public function getName(): string
            {
                return 'test.conn-only';
            }

            public function configureServiceClient(ServiceClientInterface $serviceClient, callable $next): ServiceClientInterface
            {
                $this->called = true;
                return $next($serviceClient);
            }
        };

        new WorkflowClient($this->mockServiceClient(), pluginRegistry: new PluginRegistry([$plugin]));

        \Testo\Assert::true($called);
    }

    #[\Testo\Test]
    public function testConnectionPluginCanInterceptByWrappingNext(): void
    {
        $order = [];
        $plugin = new class($order) implements ConnectionPluginInterface {
            use ConnectionPluginTrait;

            public function __construct(private array &$order) {}

            public function getName(): string
            {
                return 'test.interceptor';
            }

            public function configureServiceClient(ServiceClientInterface $serviceClient, callable $next): ServiceClientInterface
            {
                $this->order[] = 'before';
                $client = $next($serviceClient);
                $this->order[] = 'after';
                return $client;
            }
        };

        new WorkflowClient($this->mockServiceClient(), pluginRegistry: new PluginRegistry([$plugin]));

        \Testo\Assert::same($order, ['before', 'after']);
    }

    private function mockServiceClient(): ServiceClientInterface
    {
        $context = \JMac\Testing\Double::for(ContextInterface::class);
        $context->allows('getMetadata')->returns([]);
        $context->allows('withMetadata')->returns($context);

        $client = \JMac\Testing\Double::for(ServiceClientInterface::class);
        $client->allows('getContext')->returns($context);
        $client->allows('withContext')->returns($client);
        $client->allows('withAuthKey')->returns($client);

        return $client;
    }
}
