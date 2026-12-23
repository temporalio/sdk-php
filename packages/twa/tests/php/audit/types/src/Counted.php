<?php

declare(strict_types=1);

namespace Example\Types;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Counted
{
    #[WorkflowMethod]
    public function run()
    {
        $counter = Workflow::newActivityStub(Counter::class, ActivityOptions::new()->withStartToCloseTimeout(10));
        $count = yield $counter->count();
        if ($count === 0) {
            yield $counter->none();
        } else {
            yield $counter->some();
        }

        return 1;
    }
}
