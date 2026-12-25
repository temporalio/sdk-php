<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class WaitsForNote
{
    private int $count = 0;

    #[WorkflowMethod('Example')]
    public function run()
    {
        yield Workflow::await(fn(): bool => $this->count === 1);
    }

    #[SignalMethod]
    public function note()
    {
        $this->count = 1;
    }
}
