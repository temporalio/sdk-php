<?php

declare(strict_types=1);

namespace App\State;

use Temporal\Workflow;
use Temporal\Workflow\ChildWorkflowOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ChildExecutionWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $stub = Workflow::newUntypedChildWorkflowStub('Child', ChildWorkflowOptions::new()->withWorkflowId('child'));
        yield $stub->start();
        $execution = yield $stub->getExecution();

        return [$stub->getChildWorkflowType(), $execution->getID()];
    }
}
