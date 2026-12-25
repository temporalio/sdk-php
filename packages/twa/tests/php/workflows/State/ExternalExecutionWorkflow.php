<?php

declare(strict_types=1);

namespace App\State;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowExecution;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ExternalExecutionWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $stub = Workflow::newUntypedExternalWorkflowStub(new WorkflowExecution('other', 'run'));
        if ($stub->getExecution()->getID() === 'other') {
            yield $stub->cancel();
        }

        return $stub->getExecution()->getID();
    }
}
