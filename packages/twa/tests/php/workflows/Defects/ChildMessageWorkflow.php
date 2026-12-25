<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ChildMessageWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        try {
            yield Workflow::executeChildWorkflow('Child', [], Workflow\ChildWorkflowOptions::new(), 'string');
        } catch (\Throwable $e) {
            return $e->getPrevious()->getMessage();
        }

        return 'done';
    }
}
