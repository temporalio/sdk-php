<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class StopsOnNote
{
    private int $count = 0;

    #[WorkflowMethod('Example')]
    public function run()
    {
        yield Workflow::await(fn(): bool => $this->count === 5);
    }

    #[SignalMethod]
    public function note()
    {
        intdiv(1, $this->count);
    }
}
