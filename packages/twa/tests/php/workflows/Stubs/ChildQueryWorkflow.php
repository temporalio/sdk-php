<?php

declare(strict_types=1);

namespace App\Stubs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ChildQueryWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $child = Workflow::newChildWorkflowStub(CountedWorkflow::class);
        $result = $child->run();
        $count = yield $child->count();
        yield $result;

        return $count;
    }
}
