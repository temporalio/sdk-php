<?php

declare(strict_types=1);

namespace Example\Small;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Races
{
    #[WorkflowMethod]
    public function run()
    {
        $short = Workflow::timer(1);
        yield Workflow::timer(1);
        $long = Workflow::timer(9);
        $next = Workflow::timer(5);
        yield $next;
        yield $long;
    }
}
