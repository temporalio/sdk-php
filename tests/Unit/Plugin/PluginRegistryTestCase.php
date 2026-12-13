<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Plugin;

use Temporal\Plugin\AbstractPlugin;
use Temporal\Plugin\ClientPluginContext;
use Temporal\Plugin\ClientPluginInterface;
use Temporal\Plugin\PluginRegistry;
use Temporal\Plugin\ScheduleClientPluginInterface;
use Temporal\Plugin\WorkerPluginInterface;
use Temporal\Plugin\WorkerPluginTrait;

#[\Testo\Filter\Group('unit', 'plugin')]
class PluginRegistryTestCase
{
    #[\Testo\Test]
    public function testAddAndRetrievePlugins(): void
    {
        $plugin1 = $this->createPlugin('plugin-1');
        $plugin2 = $this->createPlugin('plugin-2');

        $registry = new PluginRegistry([$plugin1, $plugin2]);

        // AbstractPlugin implements all three interfaces (via TemporalPluginInterface),
        // so we can retrieve both via any of them
        $plugins = $registry->getPlugins(ClientPluginInterface::class);
        \Testo\Assert::count($plugins, 2);
        \Testo\Assert::same($plugins[0], $plugin1);
        \Testo\Assert::same($plugins[1], $plugin2);
    }

    #[\Testo\Test]
    public function testDuplicateThrowsException(): void
    {
        $plugin1 = $this->createPlugin('my-plugin');
        $plugin2 = $this->createPlugin('my-plugin');

        \Testo\Expect::exception(\RuntimeException::class)->withMessageContaining('Duplicate plugin "my-plugin"');

        new PluginRegistry([$plugin1, $plugin2]);
    }

    #[\Testo\Test]
    public function testDuplicateViaAddThrowsException(): void
    {
        $registry = new PluginRegistry();
        $registry->add($this->createPlugin('dup-plugin'));

        \Testo\Expect::exception(\RuntimeException::class)->withMessageContaining('Duplicate plugin "dup-plugin"');

        $registry->add($this->createPlugin('dup-plugin'));
    }

    #[\Testo\Test]
    public function testMergeThrowsOnDuplicates(): void
    {
        $plugin1 = $this->createPlugin('plugin-a');
        $plugin2 = $this->createPlugin('plugin-b');
        $plugin3 = $this->createPlugin('plugin-a'); // duplicate

        $registry = new PluginRegistry([$plugin1]);

        \Testo\Expect::exception(\RuntimeException::class)->withMessageContaining('Duplicate plugin "plugin-a"');

        $registry->merge([$plugin2, $plugin3]);
    }

    #[\Testo\Test]
    public function testGetPluginsByInterface(): void
    {
        $clientPlugin = new class implements ClientPluginInterface {
            public function getName(): string
            {
                return 'client-only';
            }

            public function configureClient(ClientPluginContext $context, callable $next): void {}
        };

        $workerPlugin = new class implements WorkerPluginInterface {
            use WorkerPluginTrait;

            public function getName(): string
            {
                return 'worker-only';
            }
        };

        $bothPlugin = $this->createPlugin('both');

        $registry = new PluginRegistry([$clientPlugin, $workerPlugin, $bothPlugin]);

        $clientPlugins = $registry->getPlugins(ClientPluginInterface::class);
        \Testo\Assert::count($clientPlugins, 2);
        \Testo\Assert::same($clientPlugins[0], $clientPlugin);
        \Testo\Assert::same($clientPlugins[1], $bothPlugin);

        $workerPlugins = $registry->getPlugins(WorkerPluginInterface::class);
        \Testo\Assert::count($workerPlugins, 2);
        \Testo\Assert::same($workerPlugins[0], $workerPlugin);
        \Testo\Assert::same($workerPlugins[1], $bothPlugin);

        $schedulePlugins = $registry->getPlugins(ScheduleClientPluginInterface::class);
        \Testo\Assert::count($schedulePlugins, 1);
        \Testo\Assert::same($schedulePlugins[0], $bothPlugin);
    }

    #[\Testo\Test]
    public function testEmptyRegistry(): void
    {
        $registry = new PluginRegistry();

        \Testo\Assert::same($registry->getPlugins(ClientPluginInterface::class), []);
    }

    private function createPlugin(string $name): AbstractPlugin
    {
        return new class($name) extends AbstractPlugin {};
    }
}
