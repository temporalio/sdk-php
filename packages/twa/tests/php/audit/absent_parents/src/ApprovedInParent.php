<?php

declare(strict_types=1);

namespace Example\Absent;

use Acme\ApprovedWorkflow;
use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ApprovedInParent extends ApprovedWorkflow
{
    private bool $isApproved = false;

    #[WorkflowMethod]
    public function run()
    {
        $activities = Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5));
        yield Workflow::await(fn() => $this->isApproved);
        yield $activities->execute('notify');

        return 'done';
    }
}
