<?php

declare(strict_types=1);

namespace Bench;

use React\Promise\PromiseInterface;
use Temporal\Workflow;
use Temporal\Workflow\Mutex;
use Temporal\Workflow\QueryMethod;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\UpdateMethod;
use Temporal\Workflow\UpdateValidatorMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

use function React\Promise\all;

const TICK = 0.001;

#[WorkflowInterface]
class TimersParWorkflow
{
    #[WorkflowMethod(name: 'timers_par')]
    public function handle(int $n)
    {
        $timers = [];
        for ($i = 0; $i < $n; $i++) {
            $timers[] = Workflow::timer(TICK);
        }
        yield all($timers);
        return $n;
    }
}

#[WorkflowInterface]
class TimersSeqWorkflow
{
    #[WorkflowMethod(name: 'timers_seq')]
    public function handle(int $n)
    {
        for ($i = 0; $i < $n; $i++) {
            yield Workflow::timer(TICK);
        }
        return $n;
    }
}

#[WorkflowInterface]
class ScopesWorkflow
{
    #[WorkflowMethod(name: 'scopes')]
    public function handle(int $n)
    {
        $scopes = [];
        for ($i = 0; $i < $n; $i++) {
            $scopes[] = Workflow::async(static function () {
                yield Workflow::timer(TICK);
                return 1;
            });
        }
        yield all($scopes);
        return $n;
    }
}

#[WorkflowInterface]
class ScopesCancelWorkflow
{
    #[WorkflowMethod(name: 'scopes_cancel')]
    public function handle(int $n)
    {
        $scopes = [];
        $settled = [];
        for ($i = 0; $i < $n; $i++) {
            $scope = Workflow::async(static function () {
                yield Workflow::timer(3600);
            });
            $scopes[] = $scope;
            $settled[] = $scope->then(static fn() => 0, static fn() => 1);
        }
        yield Workflow::timer(TICK);
        foreach ($scopes as $scope) {
            $scope->cancel();
        }
        $results = yield all($settled);
        return \array_sum($results);
    }
}

#[WorkflowInterface]
class SideEffectsWorkflow
{
    #[WorkflowMethod(name: 'side_effects')]
    public function handle(int $n)
    {
        $sum = 0;
        for ($i = 0; $i < $n; $i++) {
            $sum += yield Workflow::sideEffect(static fn(): int => $i);
        }
        return $sum;
    }
}

#[WorkflowInterface]
class VersionsWorkflow
{
    #[WorkflowMethod(name: 'versions')]
    public function handle(int $n)
    {
        $sum = 0;
        for ($i = 0; $i < $n; $i++) {
            $sum += yield Workflow::getVersion('change-' . $i, Workflow::DEFAULT_VERSION, 1);
        }
        return $sum;
    }
}

#[WorkflowInterface]
class UuidWorkflow
{
    #[WorkflowMethod(name: 'uuid')]
    public function handle(int $n)
    {
        $ids = [];
        for ($i = 0; $i < $n; $i++) {
            $ids[] = (yield Workflow::uuid4())->toString();
        }
        return \count(\array_unique($ids));
    }
}

#[WorkflowInterface]
class SignalsWorkflow
{
    private int $count = 0;

    #[WorkflowMethod(name: 'signals')]
    public function handle(int $n)
    {
        yield Workflow::await(fn(): bool => $this->count >= $n);
        return $this->count;
    }

    #[SignalMethod]
    public function add(int $value): void
    {
        $this->count += $value;
    }
}

#[WorkflowInterface]
class UpdatesWorkflow
{
    private int $count = 0;
    private bool $exit = false;

    #[WorkflowMethod(name: 'updates')]
    public function handle()
    {
        yield Workflow::await(fn(): bool => $this->exit);
        return $this->count;
    }

    #[UpdateMethod]
    public function add(int $value): int
    {
        $this->count += $value;
        return $this->count;
    }

    #[UpdateValidatorMethod(forUpdate: 'add')]
    public function validateAdd(int $value): void
    {
        if ($value < 0) {
            throw new \InvalidArgumentException('negative');
        }
    }

    #[SignalMethod]
    public function exit(): void
    {
        $this->exit = true;
    }
}

#[WorkflowInterface]
class QueriesWorkflow
{
    private int $count = 0;
    private bool $exit = false;

    #[WorkflowMethod(name: 'queries')]
    public function handle()
    {
        yield Workflow::await(fn(): bool => $this->exit);
        return $this->count;
    }

    #[QueryMethod]
    public function get(): int
    {
        return ++$this->count;
    }

    #[SignalMethod]
    public function exit(): void
    {
        $this->exit = true;
    }
}

#[WorkflowInterface]
class ChildWorkflow
{
    #[WorkflowMethod(name: 'child')]
    public function handle(int $i)
    {
        yield Workflow::timer(TICK);
        return $i;
    }
}

#[WorkflowInterface]
class ChildrenWorkflow
{
    #[WorkflowMethod(name: 'children')]
    public function handle(int $n)
    {
        $children = [];
        for ($i = 0; $i < $n; $i++) {
            $children[] = Workflow::executeChildWorkflow('child', [$i], returnType: 'int');
        }
        $results = yield all($children);
        return \array_sum($results);
    }
}

#[WorkflowInterface]
class AwaitTimeoutWorkflow
{
    #[WorkflowMethod(name: 'await_timeout')]
    public function handle(int $n)
    {
        $timeouts = 0;
        for ($i = 0; $i < $n; $i++) {
            $done = yield Workflow::awaitWithTimeout(TICK, static fn(): bool => false);
            $timeouts += $done ? 0 : 1;
        }
        return $timeouts;
    }
}

#[WorkflowInterface]
class MemoWorkflow
{
    #[WorkflowMethod(name: 'memo')]
    public function handle(int $n)
    {
        for ($i = 0; $i < $n; $i++) {
            Workflow::upsertMemo(['key' . ($i % 10) => $i]);
            if ($i % 10 === 9) {
                yield Workflow::timer(TICK);
            }
        }
        return $n;
    }
}

#[WorkflowInterface]
class ContinueAsNewWorkflow
{
    #[WorkflowMethod(name: 'continue_as_new')]
    public function handle(int $left)
    {
        yield Workflow::timer(TICK);
        if ($left > 0) {
            return Workflow::continueAsNew('continue_as_new', [$left - 1]);
        }
        return 0;
    }
}

#[WorkflowInterface]
class MutexWorkflow
{
    #[WorkflowMethod(name: 'mutex')]
    public function handle(int $n)
    {
        $mutex = new Mutex();
        $count = 0;
        $scopes = [];
        for ($i = 0; $i < $n; $i++) {
            $scopes[] = Workflow::runLocked($mutex, static function () use (&$count) {
                yield Workflow::timer(TICK);
                $count++;
            });
        }
        yield all($scopes);
        return $count;
    }
}

#[WorkflowInterface]
class LocalStateWorkflow
{
    #[WorkflowMethod(name: 'local_await')]
    public function handle(int $n)
    {
        $flags = [];
        $promises = [];
        for ($i = 0; $i < $n; $i++) {
            $flags[$i] = false;
            $promises[] = Workflow::await(static function () use (&$flags, $i): bool {
                return $flags[$i];
            });
        }
        for ($i = 0; $i < $n; $i++) {
            $flags[$i] = true;
            if ($i % 50 === 49) {
                yield Workflow::timer(TICK);
            }
        }
        yield all($promises);
        return $n;
    }
}

const WORKFLOWS = [
    TimersParWorkflow::class,
    TimersSeqWorkflow::class,
    ScopesWorkflow::class,
    ScopesCancelWorkflow::class,
    SideEffectsWorkflow::class,
    VersionsWorkflow::class,
    UuidWorkflow::class,
    SignalsWorkflow::class,
    UpdatesWorkflow::class,
    QueriesWorkflow::class,
    ChildWorkflow::class,
    ChildrenWorkflow::class,
    AwaitTimeoutWorkflow::class,
    MemoWorkflow::class,
    ContinueAsNewWorkflow::class,
    MutexWorkflow::class,
    LocalStateWorkflow::class,
];
