<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Plugin;

use Temporal\DataConverter\DataConverterInterface;
use Temporal\Plugin\WorkerFactoryPluginContext;
use Temporal\Plugin\WorkerPluginContext;
use Temporal\Worker\WorkerOptions;

#[\Testo\Filter\Group('unit', 'plugin')]
class WorkerPluginContextTestCase
{
    // --- WorkerFactoryPluginContext ---

    #[\Testo\Test]
    public function testFactoryContextBuilderPattern(): void
    {
        $context = new WorkerFactoryPluginContext();

        \Testo\Assert::null($context->getDataConverter());
    }

    #[\Testo\Test]
    public function testFactoryContextSetters(): void
    {
        $context = new WorkerFactoryPluginContext();
        $converter = \JMac\Testing\Double::for(DataConverterInterface::class);

        $result = $context->setDataConverter($converter);

        \Testo\Assert::same($result, $context);
        \Testo\Assert::same($context->getDataConverter(), $converter);
    }

    // --- WorkerPluginContext ---

    #[\Testo\Test]
    public function testWorkerContextBuilderPattern(): void
    {
        $options = WorkerOptions::new();
        $context = new WorkerPluginContext('test-queue', $options);

        \Testo\Assert::same($context->getTaskQueue(), 'test-queue');
        \Testo\Assert::same($context->getWorkerOptions(), $options);
        \Testo\Assert::null($context->getExceptionInterceptor());
        \Testo\Assert::same($context->getInterceptors(), []);
    }

    #[\Testo\Test]
    public function testWorkerContextSetWorkerOptions(): void
    {
        $context = new WorkerPluginContext('test-queue', WorkerOptions::new());
        $newOptions = WorkerOptions::new();

        $result = $context->setWorkerOptions($newOptions);

        \Testo\Assert::same($result, $context);
        \Testo\Assert::same($context->getWorkerOptions(), $newOptions);
    }
}
