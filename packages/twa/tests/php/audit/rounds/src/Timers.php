<?php

declare(strict_types=1);

namespace Example\Rounds;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Timers
{
    #[WorkflowMethod]
    public function run(): \Generator
    {
        yield Workflow::timer(1);
        $short = Workflow::timer(60);
        $long = Workflow::timer(120);
        yield $short;
        yield Workflow::executeActivity('remind', [], ActivityOptions::new()->withStartToCloseTimeout(5));
        yield $long;
    }
}
