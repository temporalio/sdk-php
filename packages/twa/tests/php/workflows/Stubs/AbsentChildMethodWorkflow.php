<?php

declare(strict_types=1);

namespace App\Stubs;

use App\ChildWorkflow;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AbsentChildMethodWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $child = Workflow::newChildWorkflowStub(ChildWorkflow::class);

        return yield $child->start('Ann');
    }
}
