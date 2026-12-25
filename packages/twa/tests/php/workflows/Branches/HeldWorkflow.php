<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class HeldWorkflow
{
    private int $pings = 0;

    #[WorkflowMethod]
    public function run($approved)
    {
        yield Workflow::await(fn() => $approved);

        return $this->pings;
    }

    #[SignalMethod]
    public function ping(): void
    {
        $this->pings++;
    }
}
