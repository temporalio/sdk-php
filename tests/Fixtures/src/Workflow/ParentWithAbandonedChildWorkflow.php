<?php

declare(strict_types=1);

namespace Temporal\Tests\Workflow;

use Temporal\Workflow;
use Temporal\Workflow\ChildWorkflowOptions;
use Temporal\Workflow\ParentClosePolicy;
use Temporal\Workflow\WorkflowMethod;

#[Workflow\WorkflowInterface]
class ParentWithAbandonedChildWorkflow
{
    #[WorkflowMethod]
    public function start(int $childTimeoutInSeconds, bool $shouldWaitForChild): string
    {
        $child = Workflow::newUntypedChildWorkflowStub(
            'abandoned_workflow',
            ChildWorkflowOptions::new()
                ->withParentClosePolicy(ParentClosePolicy::POLICY_ABANDON),
        );

        $child->start($childTimeoutInSeconds);
        if ($shouldWaitForChild) {
            return $child->getResult();
        }

        return 'Welcome from parent';
    }
}
