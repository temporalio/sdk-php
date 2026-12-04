<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Bench\WorkflowLoad;

use PHPUnit\Framework\Attributes\Test;
use Temporal\Activity;
use Temporal\Activity\ActivityOptions;
use Temporal\Client\WorkflowClientInterface;
use Temporal\Client\WorkflowOptions;
use Temporal\Tests\Acceptance\App\Runtime\Feature;
use Temporal\Tests\Acceptance\App\TestCase;
use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

class WorkflowLoadBench extends TestCase
{
    private const WORKFLOWS = 500;
    private const TYPES = ['Bench_Seq', 'Bench_Par', 'Bench_Timers', 'Bench_Signals'];
    private const REPORT = 'runtime/tests/workflow-load-bench.json';

    #[Test]
    public function runWorkflows(WorkflowClientInterface $client, Feature $feature): void
    {
        $stubs = [];
        $startedAt = \hrtime(true);
        for ($i = 0; $i < self::WORKFLOWS; $i++) {
            $type = self::TYPES[$i % \count(self::TYPES)];
            $stub = $client->newUntypedWorkflowStub($type, WorkflowOptions::new()->withTaskQueue($feature->taskQueue));
            $client->start($stub);
            if ($type === 'Bench_Signals') {
                $stub->signal('add', 1);
                $stub->signal('add', 2);
                $stub->signal('add', 3);
            }
            $stubs[$type][] = $stub;
        }
        $awaitedAt = \hrtime(true);
        $awaitMs = [];
        $done = 0;
        foreach ($stubs as $type => $list) {
            $typeStartedAt = \hrtime(true);
            foreach ($list as $stub) {
                $stub->getResult(timeout: 120);
                $done++;
            }
            $awaitMs[$type] = \intdiv(\hrtime(true) - $typeStartedAt, 1_000_000);
        }
        $finishedAt = \hrtime(true);

        \file_put_contents(self::REPORT, \json_encode([
            'workflows' => $done,
            'start_ms' => \intdiv($awaitedAt - $startedAt, 1_000_000),
            'await_ms' => \intdiv($finishedAt - $awaitedAt, 1_000_000),
            'await_ms_by_type' => $awaitMs,
        ], \JSON_PRETTY_PRINT));
        self::assertSame(self::WORKFLOWS, $done);
    }
}

#[WorkflowInterface]
class SeqWorkflow
{
    #[WorkflowMethod(name: 'Bench_Seq')]
    public function handle()
    {
        $activity = Workflow::newActivityStub(BenchActivity::class, options());
        for ($i = 0; $i < 5; $i++) {
            yield $activity->echo($i);
        }

        return 'ok';
    }
}

#[WorkflowInterface]
class ParWorkflow
{
    #[WorkflowMethod(name: 'Bench_Par')]
    public function handle()
    {
        $activity = Workflow::newActivityStub(BenchActivity::class, options());
        $promises = [];
        for ($i = 0; $i < 10; $i++) {
            $promises[] = $activity->echo($i);
        }
        yield \React\Promise\all($promises);

        return 'ok';
    }
}

#[WorkflowInterface]
class TimersWorkflow
{
    #[WorkflowMethod(name: 'Bench_Timers')]
    public function handle()
    {
        yield \React\Promise\all([Workflow::timer(1), Workflow::timer(1), Workflow::timer(1)]);
        yield Workflow::timer(1);

        return 'ok';
    }
}

#[WorkflowInterface]
class SignalsWorkflow
{
    private int $sum = 0;
    private int $count = 0;

    #[WorkflowMethod(name: 'Bench_Signals')]
    public function handle()
    {
        yield Workflow::await(fn(): bool => $this->count === 3);
        $activity = Workflow::newActivityStub(BenchActivity::class, options());

        return yield $activity->echo($this->sum);
    }

    #[SignalMethod]
    public function add(int $value): void
    {
        $this->sum += $value;
        $this->count++;
    }
}

#[Activity\ActivityInterface(prefix: 'Bench.')]
class BenchActivity
{
    #[Activity\ActivityMethod]
    public function echo(int $value): int
    {
        return $value;
    }
}

function options(): ActivityOptions
{
    return ActivityOptions::new()->withStartToCloseTimeout(30);
}
