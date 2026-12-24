<?php

declare(strict_types=1);

namespace App\Options;

use Temporal\Workflow;
use Temporal\Workflow\ChildWorkflowOptions;
use Temporal\Workflow\ParentClosePolicy;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ParentCloseTerminateWorkflow
{
    #[WorkflowMethod]
    public function run(bool $cancels)
    {
        $stub = Workflow::newUntypedChildWorkflowStub('Child', ChildWorkflowOptions::new()->withParentClosePolicy(ParentClosePolicy::Terminate));
        yield $stub->start();
        if ($cancels) {
            $scope = Workflow::async(static fn() => yield $stub->getResult('int'));
            $scope->cancel();
        }
    }
}
