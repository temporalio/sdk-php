<?php

declare(strict_types=1);

namespace Example\Cancelled;

use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Approved
{
    private int $approvals = 0;

    #[WorkflowMethod]
    public function run()
    {
        try {
            yield Workflow::await(fn() => $this->approvals > 1);
        } catch (CanceledFailure) {
            yield Workflow::asyncDetached(static function () {
                for ($i = 0; $i < 9; $i++) {
                    yield Workflow::timer(1);
                }
            });
        }
    }

    #[SignalMethod]
    public function approve(): void
    {
        $this->approvals++;
    }
}
