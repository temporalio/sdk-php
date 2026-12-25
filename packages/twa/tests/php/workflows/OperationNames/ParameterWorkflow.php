<?php

declare(strict_types=1);

namespace App\OperationNames;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowExecution;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ParameterWorkflow
{
    #[WorkflowMethod]
    public function run(string $signal)
    {
        yield from $this->tell('pause');
        yield from $this->tell('resume');
        yield from $this->tell($signal);

        return 'done';
    }

    private function tell(string $signal)
    {
        $other = Workflow::newUntypedExternalWorkflowStub(new WorkflowExecution('other'));
        yield $other->signal($signal, [$signal]);
    }
}
