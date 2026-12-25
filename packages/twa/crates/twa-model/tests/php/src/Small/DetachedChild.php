<?php

declare(strict_types=1);

namespace Example\Small;

use Temporal\Workflow;
use Temporal\Workflow\ChildWorkflowOptions;
use Temporal\Workflow\ParentClosePolicy;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DetachedChild
{
    #[WorkflowMethod]
    public function run()
    {
        $kid = Workflow::newChildWorkflowStub(Kid::class, ChildWorkflowOptions::new()->withParentClosePolicy(ParentClosePolicy::Abandon));
        $promise = $kid->run();
        yield Workflow::timer(1);
        yield Workflow::timer(1);
    }
}
