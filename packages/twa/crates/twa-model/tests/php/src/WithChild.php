<?php

namespace Example;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class WithChild
{
    #[WorkflowMethod]
    public function run(string $name)
    {
        $child = Workflow::newChildWorkflowStub(OneActivity::class);

        return yield $child->run($name);
    }
}
