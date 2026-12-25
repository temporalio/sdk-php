<?php

declare(strict_types=1);

namespace App;

use Temporal\Activity\ActivityOptions;
use Temporal\Common\RetryOptions;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Workflow;
use Temporal\Workflow\Mutex;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\UpdateMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ClusterWorkflow
{
    private const NODES = ['n1', 'n2', 'n3'];
    private const BAD = 'BAD!';

    private ClusterState $state;
    private Mutex $lock;

    public function __construct()
    {
        $this->state = new ClusterState();
        $this->lock = new Mutex();
    }

    #[WorkflowMethod('Cluster')]
    public function run()
    {
        yield Workflow::await(fn() => $this->state->started);

        while (true) {
            yield $this->performHealthCheck();
            yield Workflow::awaitWithTimeout(600, fn() => $this->state->shutdown);

            if ($this->state->shutdown) {
                break;
            }
        }

        yield Workflow::await(fn() => Workflow::allHandlersFinished());

        return [\count($this->assignedNodes()), \count($this->badNodes())];
    }

    #[SignalMethod]
    public function start(): void
    {
        $this->state->started = true;
        foreach (self::NODES as $node) {
            $this->state->nodes[$node] = null;
        }
    }

    #[SignalMethod]
    public function shutdown()
    {
        yield Workflow::await(fn() => $this->state->started);
        $this->state->shutdown = true;
    }

    #[UpdateMethod('assign')]
    public function assign(string $job, int $count)
    {
        yield Workflow::await(fn() => $this->state->started);
        if ($this->state->shutdown) {
            throw new ApplicationFailure('The cluster is shut down', 'CannotAssign', true);
        }

        return yield Workflow::runLocked($this->lock, function () use ($job, $count) {
            if (\in_array($job, $this->state->jobs, true)) {
                return $this->assignedNodes($job);
            }

            $free = \array_keys(\array_filter($this->state->nodes, static fn($owner) => $owner === null));
            if (\count($free) < $count) {
                throw new ApplicationFailure("Cannot assign {$count} nodes", 'CannotAssign', true);
            }

            $nodes = \array_filter($free, static fn($index): bool => $index < $count, \ARRAY_FILTER_USE_KEY);
            yield Workflow::executeActivity(
                'assign_nodes',
                [$nodes, $job],
                ActivityOptions::new()->withStartToCloseTimeout('1 hour'),
                'void',
            );

            foreach ($nodes as $node) {
                $this->state->nodes[$node] = $job;
            }
            $this->state->jobs[] = $job;

            return $this->assignedNodes($job);
        });
    }

    private function performHealthCheck()
    {
        return yield Workflow::runLocked($this->lock, function () {
            try {
                $bad = yield Workflow::executeActivity(
                    'find_bad_nodes',
                    [$this->assignedNodes()],
                    ActivityOptions::new()
                        ->withStartToCloseTimeout('1 hour')
                        ->withRetryOptions(RetryOptions::new()->withMaximumAttempts(1)),
                    'array',
                );
                foreach ($bad as $node) {
                    $this->state->nodes[$node] = self::BAD;
                }
            } catch (\Throwable) {
            }
        });
    }

    private function assignedNodes(?string $job = null): array
    {
        return $job === null
            ? \array_keys(\array_filter($this->state->nodes, static fn($owner) => $owner !== null && $owner !== self::BAD))
            : \array_keys(\array_filter($this->state->nodes, static fn($owner) => $owner === $job));
    }

    private function badNodes(): array
    {
        return \array_keys(\array_filter($this->state->nodes, static fn($owner) => $owner === self::BAD));
    }
}
