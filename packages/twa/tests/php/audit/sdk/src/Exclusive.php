<?php

declare(strict_types=1);

namespace Example\Sdk;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\Mutex;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Exclusive
{
    #[WorkflowMethod]
    public function run()
    {
        $activities = Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5));
        $mutex = new Mutex();
        yield Workflow::runLocked($mutex, static fn() => yield $activities->execute('charge'));

        return 'done';
    }
}
