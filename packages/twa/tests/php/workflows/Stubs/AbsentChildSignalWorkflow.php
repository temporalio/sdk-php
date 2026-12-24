<?php

declare(strict_types=1);

namespace App\Stubs;

use App\ChildWorkflow;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AbsentChildSignalWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $child = Workflow::newChildWorkflowStub(ChildWorkflow::class);
        $result = $child->run('Ann');
        yield $child->open('go');

        return yield $result;
    }
}
