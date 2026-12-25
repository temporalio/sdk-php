<?php

namespace Example;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RegisteredApproval
{
    private bool $isApproved = false;

    #[WorkflowMethod]
    public function run()
    {
        Workflow::registerSignal('approve', function (bool $isApproved): void {
            $this->isApproved = $isApproved;
        });
        yield Workflow::await(fn() => $this->isApproved);

        return 'approved';
    }
}
