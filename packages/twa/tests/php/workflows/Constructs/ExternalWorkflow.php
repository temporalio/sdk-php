<?php

declare(strict_types=1);

namespace App\Constructs;

use App\ChildWorkflow;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowExecution;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ExternalWorkflow
{
    #[WorkflowMethod('External')]
    public function run(string $id)
    {
        $stub = Workflow::newUntypedExternalWorkflowStub(new WorkflowExecution($id . '_receiver'));
        $typed = Workflow::newExternalWorkflowStub(ChildWorkflow::class, new WorkflowExecution('child', 'run'));
        $first = $stub->signal('external', [1, 'a']);
        yield $typed->unblock('go');
        $answer = yield $first;
        yield $stub->cancel('late');

        return [$answer, $stub->getExecution()->getID()];
    }
}
