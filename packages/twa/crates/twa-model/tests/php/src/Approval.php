<?php

namespace Example;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Approval
{
    private bool $isApproved = false;

    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::await(fn() => $this->isApproved);

        return 'approved';
    }

    #[SignalMethod]
    public function approve(): void
    {
        $this->isApproved = true;
    }
}
