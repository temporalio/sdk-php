<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ChildSignalResultWorkflow
{
    #[WorkflowMethod('ChildSignalResult')]
    public function run()
    {
        $child = Workflow::newUntypedChildWorkflowStub('Child');
        yield $child->start();
        $answer = yield $child->signal('go');

        return $answer;
    }
}
