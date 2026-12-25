<?php

declare(strict_types=1);

namespace Example\Small;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Tally
{
    private int $count = 0;

    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::timer(1);
        yield Workflow::timer(1);
    }

    #[SignalMethod]
    public function add()
    {
        $this->count++;
        yield Workflow::timer($this->count);
    }
}
