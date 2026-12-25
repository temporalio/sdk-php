<?php

declare(strict_types=1);

namespace Example\Names;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class StartChild
{
    #[WorkflowMethod]
    public function run(string $name)
    {
        $child = Workflow::newUntypedChildWorkflowStub($name);

        return yield $child->execute();
    }
}
