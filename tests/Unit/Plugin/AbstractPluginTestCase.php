<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Plugin;

use Temporal\Client\ClientOptions;
use Temporal\Plugin\AbstractPlugin;
use Temporal\Plugin\ClientPluginContext;
use Temporal\Plugin\ScheduleClientPluginContext;
use Temporal\Plugin\WorkerFactoryPluginContext;
use Temporal\Plugin\WorkerPluginContext;
use Temporal\Worker\WorkerInterface;
use Temporal\Worker\WorkerOptions;

#[\Testo\Filter\Group('unit', 'plugin')]
class AbstractPluginTestCase
{
    #[\Testo\Test]
    public function testGetName(): void
    {
        $plugin = new class('test.my-plugin') extends AbstractPlugin {};

        \Testo\Assert::same($plugin->getName(), 'test.my-plugin');
    }

    #[\Testo\Test]
    public function testConfigureClientPassthrough(): void
    {
        $plugin = new class('noop') extends AbstractPlugin {};
        $context = new ClientPluginContext(new ClientOptions());

        $clone = clone $context;
        $plugin->configureClient($context, static fn() => null);

        \Testo\Assert::same($context->getClientOptions(), $clone->getClientOptions());
        \Testo\Assert::same($context->getDataConverter(), $clone->getDataConverter());
    }

    #[\Testo\Test]
    public function testConfigureScheduleClientPassthrough(): void
    {
        $plugin = new class('noop') extends AbstractPlugin {};
        $context = new ScheduleClientPluginContext(new ClientOptions());

        $clone = clone $context;
        $plugin->configureScheduleClient($context, static fn() => null);

        \Testo\Assert::same($context->getClientOptions(), $clone->getClientOptions());
        \Testo\Assert::same($context->getDataConverter(), $clone->getDataConverter());
    }

    #[\Testo\Test]
    public function testConfigureWorkerFactoryPassthrough(): void
    {
        $plugin = new class('noop') extends AbstractPlugin {};
        $context = new WorkerFactoryPluginContext();

        $clone = clone $context;
        $plugin->configureWorkerFactory($context, static fn() => null);

        \Testo\Assert::same($context->getDataConverter(), $clone->getDataConverter());
    }

    #[\Testo\Test]
    public function testConfigureWorkerPassthrough(): void
    {
        $plugin = new class('noop') extends AbstractPlugin {};
        $context = new WorkerPluginContext('test-queue', WorkerOptions::new());

        $clone = clone $context;
        $plugin->configureWorker($context, static fn() => null);

        \Testo\Assert::same($context->getWorkerOptions(), $clone->getWorkerOptions());
        \Testo\Assert::same($context->getExceptionInterceptor(), $clone->getExceptionInterceptor());
    }

    #[\Testo\Test]
    public function testInitializeWorkerNoop(): void
    {
        $plugin = new class('noop') extends AbstractPlugin {};
        $worker = \JMac\Testing\Double::for(WorkerInterface::class);

        // Should not throw
        $plugin->initializeWorker($worker, static fn() => null);
        \Testo\Assert::true(true);
    }
}
