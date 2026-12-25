<?php

declare(strict_types=1);

namespace App\Promises;

use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LateCancelWorkflow
{
    private array $log = [];

    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::timer(1);
        $follower = Promise::all([Workflow::async(static fn() => yield Workflow::timer(10))])->then(static fn() => 1);
        yield Workflow::timer(2);
        $follower->cancel();
        try {
            $this->log[] = yield $follower;
        } catch (\Throwable) {
            $this->log[] = 'cancelled';
        }

        return $this->log;
    }
}
