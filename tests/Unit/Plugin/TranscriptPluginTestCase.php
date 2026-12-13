<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Plugin;

use Temporal\Plugin\AbstractPlugin;
use Temporal\Plugin\PluginRegistry;
use Temporal\Plugin\WorkerPluginContext;
use Temporal\Plugin\WorkerPluginInterface;
use Temporal\Testing\Transcript\TranscriptActivityInterceptor;
use Temporal\Testing\Transcript\TranscriptWorkflowInterceptor;
use Temporal\Testing\Transcript\TranscriptWriter;
use Temporal\Testing\Transcript\TranscriptPlugin;
use Temporal\Tests\Unit\Logger\TranscriptTestSupport;
use Temporal\Worker\WorkerOptions;

#[\Testo\Codecov\Covers(TranscriptPlugin::class)]
final class TranscriptPluginTestCase
{
    use TranscriptTestSupport;

    #[\Testo\Test]
    public function testGetNameReturnsCanonicalIdentifier(): void
    {
        $plugin = new TranscriptPlugin($this->newWriter());

        \Testo\Assert::same($plugin->getName(), 'temporal-php.transcript');
    }

    #[\Testo\Test]
    public function testConfigureWorkerAddsActivityAndWorkflowInterceptors(): void
    {
        $writer = $this->newWriter();
        $plugin = new TranscriptPlugin($writer);
        $context = new WorkerPluginContext('test-queue', WorkerOptions::new());
        $nextCalled = false;

        $plugin->configureWorker($context, static function (WorkerPluginContext $received) use (&$nextCalled, $context): void {
            $nextCalled = true;
            \Testo\Assert::same($received, $context);
        });

        \Testo\Assert::true($nextCalled, 'next callback must be invoked');
        $interceptors = $context->getInterceptors();
        \Testo\Assert::count($interceptors, 2);
        \Testo\Assert::instanceOf($interceptors[0], TranscriptActivityInterceptor::class);
        \Testo\Assert::instanceOf($interceptors[1], TranscriptWorkflowInterceptor::class);
    }

    #[\Testo\Test]
    public function testConfigureWorkerAppendsInterceptorsWithoutClobberingExistingOnes(): void
    {
        $writer = $this->newWriter();
        $plugin = new TranscriptPlugin($writer);
        $context = new WorkerPluginContext('test-queue', WorkerOptions::new());
        $existing = new TranscriptActivityInterceptor($writer);
        $context->addInterceptor($existing);

        $plugin->configureWorker($context, static fn() => null);

        $interceptors = $context->getInterceptors();
        \Testo\Assert::count($interceptors, 3);
        \Testo\Assert::same($interceptors[0], $existing);
        \Testo\Assert::instanceOf($interceptors[1], TranscriptActivityInterceptor::class);
        \Testo\Assert::instanceOf($interceptors[2], TranscriptWorkflowInterceptor::class);
    }

    #[\Testo\Test]
    public function testRegistryExposesPluginUnderWorkerPluginInterface(): void
    {
        $registry = new PluginRegistry();
        $plugin = new TranscriptPlugin($this->newWriter());
        $registry->add($plugin);

        $workerPlugins = $registry->getPlugins(WorkerPluginInterface::class);
        \Testo\Assert::count($workerPlugins, 1);
        \Testo\Assert::same($workerPlugins[0], $plugin);
    }

    private function newWriter(): TranscriptWriter
    {
        return new TranscriptWriter($this->directory . '/' . \uniqid('plugin-', true) . '.log');
    }
}
