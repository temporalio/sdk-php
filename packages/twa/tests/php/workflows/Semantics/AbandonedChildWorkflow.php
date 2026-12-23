<?php

declare(strict_types=1);

namespace App\Semantics;

use App\ChildWorkflow;
use Temporal\Workflow;
use Temporal\Workflow\ChildWorkflowOptions;
use Temporal\Workflow\ParentClosePolicy;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AbandonedChildWorkflow
{
    #[WorkflowMethod('AbandonedChild')]
    public function run()
    {
        $child = Workflow::newChildWorkflowStub(
            ChildWorkflow::class,
            ChildWorkflowOptions::new()->withParentClosePolicy(ParentClosePolicy::Abandon),
        );

        return yield $child->run('Ada');
    }
}
