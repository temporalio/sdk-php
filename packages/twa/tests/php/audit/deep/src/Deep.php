<?php

declare(strict_types=1);

namespace Example\Deep;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Deep
{
    #[WorkflowMethod]
    public function run()
    {
        $steps = Workflow::newActivityStub(Steps::class, ActivityOptions::new()->withStartToCloseTimeout(10));
        for ($step = 0; $step < 10; $step++) {
            yield $steps->step();
        }
        $late = $steps->late();
        $later = $steps->later();

        return 1;
    }
}
