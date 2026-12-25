<?php

declare(strict_types=1);

namespace App\Stubs;

use App\ChildWorkflow;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowExecution;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AbsentExternalSignalWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $other = Workflow::newExternalWorkflowStub(ChildWorkflow::class, new WorkflowExecution('child'));

        yield $other->open('go');
    }
}
