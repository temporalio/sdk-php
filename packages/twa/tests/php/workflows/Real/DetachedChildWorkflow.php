<?php

declare(strict_types=1);

namespace App\Real;

use Temporal\Workflow;
use Temporal\Workflow\ChildWorkflowOptions;
use Temporal\Workflow\ParentClosePolicy;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DetachedChildWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $options = ChildWorkflowOptions::new()->withParentClosePolicy(ParentClosePolicy::Abandon->value);
        yield Workflow::newUntypedChildWorkflowStub('scan', $options)->start();
    }
}
