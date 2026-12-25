<?php

declare(strict_types=1);

namespace Example\Rounds;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Clock
{
    #[WorkflowMethod]
    public function run(): \Generator
    {
        $first = Workflow::now();
        yield Workflow::timer(60);
        $second = Workflow::now();
        yield Workflow::timer(60);
        if ($first == $second) {
            yield Workflow::executeActivity('remind', [], ActivityOptions::new()->withStartToCloseTimeout(5));
        }
    }
}
