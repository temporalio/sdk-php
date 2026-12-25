<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ChildResultBeforeStartWorkflow
{
    #[WorkflowMethod('ChildResultBeforeStart')]
    public function run()
    {
        return yield Workflow::newUntypedChildWorkflowStub('Child')->getResult();
    }
}
