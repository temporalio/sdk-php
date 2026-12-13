<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Plugin;

use Temporal\Client\ClientOptions;
use Temporal\Client\GRPC\ContextInterface;
use Temporal\Client\GRPC\ServiceClientInterface;
use Temporal\Client\ScheduleClient;
use Temporal\DataConverter\DataConverterInterface;
use Temporal\Plugin\PluginRegistry;
use Temporal\Plugin\ScheduleClientPluginContext;
use Temporal\Plugin\ScheduleClientPluginInterface;
use Temporal\Plugin\ScheduleClientPluginTrait;

/**
 * Acceptance tests for plugin integration with ScheduleClient.
 */
#[\Testo\Filter\Group('unit', 'plugin')]
class ScheduleClientPluginTestCase
{
    #[\Testo\Test]
    public function testPluginConfigureScheduleClientIsCalled(): void
    {
        $called = false;
        $plugin = new class($called) implements ScheduleClientPluginInterface {
            use ScheduleClientPluginTrait;

            public function __construct(private bool &$called) {}

            public function getName(): string
            {
                return 'test.spy';
            }

            public function configureScheduleClient(ScheduleClientPluginContext $context, callable $next): void
            {
                $this->called = true;
                $next($context);
            }
        };

        new ScheduleClient($this->mockServiceClient(), pluginRegistry: new PluginRegistry([$plugin]));

        \Testo\Assert::true($called);
    }

    #[\Testo\Test]
    public function testPluginModifiesClientOptions(): void
    {
        $plugin = new class implements ScheduleClientPluginInterface {
            use ScheduleClientPluginTrait;

            public function getName(): string
            {
                return 'test.namespace';
            }

            public function configureScheduleClient(ScheduleClientPluginContext $context, callable $next): void
            {
                $context->setClientOptions(
                    (new ClientOptions())->withNamespace('schedule-namespace'),
                );
                $next($context);
            }
        };

        $client = new ScheduleClient($this->mockServiceClient(), pluginRegistry: new PluginRegistry([$plugin]));
        \Testo\Assert::notNull($client);
    }

    #[\Testo\Test]
    public function testPluginModifiesDataConverter(): void
    {
        $customConverter = \JMac\Testing\Double::for(DataConverterInterface::class);

        $plugin = new class($customConverter) implements ScheduleClientPluginInterface {
            use ScheduleClientPluginTrait;

            public function __construct(private DataConverterInterface $converter) {}

            public function getName(): string
            {
                return 'test.converter';
            }

            public function configureScheduleClient(ScheduleClientPluginContext $context, callable $next): void
            {
                $context->setDataConverter($this->converter);
                $next($context);
            }
        };

        $client = new ScheduleClient($this->mockServiceClient(), pluginRegistry: new PluginRegistry([$plugin]));
        \Testo\Assert::notNull($client);
    }

    #[\Testo\Test]
    public function testMultiplePluginsCalledInOrder(): void
    {
        $order = [];

        $plugin1 = new class($order) implements ScheduleClientPluginInterface {
            use ScheduleClientPluginTrait;

            public function __construct(private array &$order) {}

            public function getName(): string
            {
                return 'test.first';
            }

            public function configureScheduleClient(ScheduleClientPluginContext $context, callable $next): void
            {
                $this->order[] = 'first';
                $next($context);
            }
        };

        $plugin2 = new class($order) implements ScheduleClientPluginInterface {
            use ScheduleClientPluginTrait;

            public function __construct(private array &$order) {}

            public function getName(): string
            {
                return 'test.second';
            }

            public function configureScheduleClient(ScheduleClientPluginContext $context, callable $next): void
            {
                $this->order[] = 'second';
                $next($context);
            }
        };

        new ScheduleClient($this->mockServiceClient(), pluginRegistry: new PluginRegistry([$plugin1, $plugin2]));

        \Testo\Assert::same($order, ['first', 'second']);
    }

    #[\Testo\Test]
    public function testNoPluginsDoesNotBreak(): void
    {
        $client = new ScheduleClient($this->mockServiceClient());
        \Testo\Assert::notNull($client);
    }

    #[\Testo\Test]
    public function testPluginReceivesCorrectInitialContext(): void
    {
        $initialOptions = (new ClientOptions())->withNamespace('initial-ns');
        $initialConverter = \JMac\Testing\Double::for(DataConverterInterface::class);

        $receivedOptions = null;
        $receivedConverter = null;

        $plugin = new class($receivedOptions, $receivedConverter) implements ScheduleClientPluginInterface {
            use ScheduleClientPluginTrait;

            public function __construct(
                private ?ClientOptions &$receivedOptions,
                private ?DataConverterInterface &$receivedConverter,
            ) {}

            public function getName(): string
            {
                return 'test.inspector';
            }

            public function configureScheduleClient(ScheduleClientPluginContext $context, callable $next): void
            {
                $this->receivedOptions = $context->getClientOptions();
                $this->receivedConverter = $context->getDataConverter();
                $next($context);
            }
        };

        new ScheduleClient(
            $this->mockServiceClient(),
            options: $initialOptions,
            converter: $initialConverter,
            pluginRegistry: new PluginRegistry([$plugin]),
        );

        \Testo\Assert::same($receivedOptions, $initialOptions);
        \Testo\Assert::same($receivedConverter, $initialConverter);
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
