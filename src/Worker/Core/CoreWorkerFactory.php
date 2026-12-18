<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Worker\Core;

use Google\Protobuf\Internal\Message;
use Temporal\Internal\Bridge\Bridge;
use Psr\Log\LoggerInterface;
use Temporal\Api\History\V1\History;
use Temporal\Client\WorkflowClient;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\DataConverterInterface;
use Temporal\Internal\Interceptor\Pipeline;
use Temporal\Plugin\PluginRegistry;
use Temporal\Plugin\WorkerPluginInterface;
use Temporal\Worker\Logger\StderrLogger;
use Temporal\Worker\ServiceCredentials;
use Temporal\Worker\Transport\Command\CommandInterface;
use Temporal\Worker\Transport\Command\ServerRequestInterface;
use Temporal\Worker\Transport\Command\ServerResponseInterface;
use Temporal\Worker\Transport\HostConnectionInterface;
use Temporal\Worker\Transport\RPCConnectionInterface;
use Temporal\Worker\WorkerInterface;
use Temporal\Worker\WorkflowPanicPolicy;
use Temporal\WorkerFactory;

/**
 * @psalm-suppress PropertyNotSetInConstructor
 */
class CoreWorkerFactory extends WorkerFactory
{
    private CoreOptions $options;
    private CoreWorkerConfig $config;
    private ActivityTasks $activityTasks;
    private LoggerInterface $logger;
    private \Stringable|string $apiKey;

    /** @var null|\Closure(class-string<Message>, string): void */
    private ?\Closure $wire = null;

    public static function create(
        ?DataConverterInterface $converter = null,
        ?RPCConnectionInterface $rpc = null,
        ?ServiceCredentials $credentials = null,
        ?PluginRegistry $pluginRegistry = null,
        ?WorkflowClient $client = null,
        ?string $address = null,
        ?string $namespace = null,
        ?LoggerInterface $logger = null,
    ): static {
        $converter ??= DataConverter::createDefault();
        $rpc ??= new ActivityTasks();
        if (!$rpc instanceof ActivityTasks) {
            throw new \InvalidArgumentException(\sprintf('The sdk-core transport needs %s as the RPC connection', ActivityTasks::class));
        }
        /** @psalm-suppress UnsafeInstantiation */
        $factory = new static($converter, $rpc, $credentials, $pluginRegistry, $client);
        $factory->activityTasks = $rpc;
        $factory->options = CoreOptions::create($address, $namespace, $credentials);
        $factory->config = new CoreWorkerConfig($factory->options, $factory->marshaller);
        $factory->logger = $logger ?? new StderrLogger();
        $factory->apiKey = $factory->options->apiKey ?? '';

        return $factory;
    }

    public function updateApiKey(\Stringable|string $key): void
    {
        $this->apiKey = $key;
    }

    public function run(?HostConnectionInterface $host = null): int
    {
        if ($host !== null) {
            throw new \InvalidArgumentException('The sdk-core transport does not use a host connection');
        }

        $role = CoreRole::fromEnvironment();

        return $this->serve($role ?? CoreRole::All, $role !== null);
    }

    /**
     * @param \Closure(class-string<Message>, string): void $wire
     * @internal
     */
    public function observeWire(\Closure $wire): void
    {
        $this->wire = $wire;
    }

    public function replay(History $history, string $workflowId): void
    {
        $events = $history->getEvents();
        if (\count($events) === 0) {
            throw new \InvalidArgumentException('The history has no events');
        }
        $taskQueue = (string) $events[0]->getWorkflowExecutionStartedEventAttributes()?->getTaskQueue()?->getName();
        $worker = $this->findWorkerByTaskQueue($taskQueue);

        $bridge = Bridge::shared();
        $bridge->useLogger($this->logger);
        (new CoreReplayer($bridge))->replay(
            $history,
            $workflowId,
            ['nondeterminism_fails_workflow' => false] + $this->config->build($worker, CoreRole::Workflow),
            $this->activations($worker, $this->dispatch(...)),
        );
    }

    private function serve(CoreRole $role, bool $supervised): int
    {
        $bridge = Bridge::shared();
        $bridge->useLogger($this->logger);
        $this->activityTasks->bind($bridge, $this->dispatch(...), $this->converter, $this->options->namespace);
        $loop = new CoreWorkerLoop(
            $bridge,
            $this->activityTasks,
            $this->logger,
            $supervised ? \posix_getppid() : null,
            fn(): string => (string) $this->apiKey,
            $this->wire,
        );

        return Pipeline::prepare($this->pluginRegistry->getPlugins(WorkerPluginInterface::class))
            ->with(fn(): int => $loop->serve(fn(): array => $this->workerHandles($bridge, $role)), 'run')($this);
    }

    /**
     * @return list<CoreWorkerHandle>
     */
    private function workerHandles(Bridge $bridge, CoreRole $role): array
    {
        $handles = [];
        try {
            foreach ($this->queues as $worker) {
                $config = $this->config->build($worker, $role);
                if ($config['workflows'] || $config['remote_activities']) {
                    $handles[] = new CoreWorkerHandle(
                        $bridge->newWorker(['connection' => $this->config->connection($worker, (string) $this->apiKey)] + $config),
                        (string) $worker->getID(),
                        $this->activations($worker, $this->dispatch(...)),
                        $config['workflows'],
                        $config['local_activities'] || $config['remote_activities'],
                    );
                }
            }
        } catch (\Throwable $e) {
            $bridge->shutdownWorkers(\array_map(static fn(CoreWorkerHandle $handle): \FFI\CData => $handle->core, $handles));
            throw $e;
        }
        if ($handles === []) {
            $this->logger->info(\sprintf('No task queue needs a %s process, exiting', $role->value));
        }

        return $handles;
    }

    private function activations(WorkerInterface $worker, \Closure $dispatch): WorkflowActivations
    {
        $behaviors = [];
        $dynamicBehavior = 0;
        foreach ($worker->getWorkflows() as $workflow) {
            if ($workflow->isDynamic()) {
                $dynamicBehavior = $workflow->getVersioningBehavior()->value;
                continue;
            }
            $behaviors[$workflow->getID()] = $workflow->getVersioningBehavior()->value;
        }

        return new WorkflowActivations(
            $this->converter,
            $dispatch,
            $this->options->namespace,
            (string) $worker->getID(),
            $behaviors,
            $dynamicBehavior,
            $worker->getOptions()->workflowPanicPolicy === WorkflowPanicPolicy::FailWorkflow,
        );
    }

    /**
     * @param list<CommandInterface> $commands
     * @return list<CommandInterface>
     */
    private function dispatch(array $commands, array $headers): array
    {
        /** @var list<ServerRequestInterface|ServerResponseInterface> $commands */
        $this->dispatchCommands($commands, $headers);

        return \iterator_to_array($this->responses, false);
    }
}
