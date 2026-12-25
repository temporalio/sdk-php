<?php

declare(strict_types=1);

namespace Example\Sdk;

use Temporal\Workflow;
use Temporal\Workflow\ChildWorkflowOptions;
use Temporal\Workflow\ParentClosePolicy;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Detached
{
    #[WorkflowMethod]
    public function run()
    {
        $options = ChildWorkflowOptions::new()->withParentClosePolicy(ParentClosePolicy::Abandon->value);
        yield Workflow::newUntypedChildWorkflowStub('report', $options)->start();

        return 'done';
    }
}
