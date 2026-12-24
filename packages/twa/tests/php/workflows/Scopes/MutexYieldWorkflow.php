<?php

declare(strict_types=1);

namespace App\Scopes;

use Temporal\Workflow;
use Temporal\Workflow\Mutex;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class MutexYieldWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $mutex = new Mutex();
        $mutex->tryLock();
        Workflow::async(static function () use ($mutex) {
            yield Workflow::timer(1);
            $mutex->unlock();
        });
        yield $mutex;

        return $mutex->isLocked();
    }
}
