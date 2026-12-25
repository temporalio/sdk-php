<?php

declare(strict_types=1);

namespace App\Scopes;

use Temporal\Activity\ActivityOptions;
use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\Mutex;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class MutexOrderWorkflow
{
    private array $log = [];

    #[WorkflowMethod]
    public function run()
    {
        $mutex = new Mutex();
        $work = function (string $name) use ($mutex) {
            return function () use ($name, $mutex) {
                yield $mutex->lock();
                $this->log[] = $name;
                yield Workflow::executeActivity('a', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int');
                $mutex->unlock();
            };
        };
        $scopes = [Workflow::async($work('first')), Workflow::async($work('second')), Workflow::async($work('third'))];
        $this->log[] = $mutex->isLocked();
        $this->log[] = $mutex->tryLock();
        yield Promise::all($scopes);
        $this->log[] = $mutex->tryLock();
        $this->log[] = $mutex->tryLock();
        $mutex->unlock();
        $mutex->unlock();
        $this->log[] = $mutex->isLocked();

        return $this->log;
    }
}
