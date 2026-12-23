<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UntypedChildStartWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $child = Workflow::newUntypedChildWorkflowStub('Child');

        return yield $child->start('Ann');
    }
}
