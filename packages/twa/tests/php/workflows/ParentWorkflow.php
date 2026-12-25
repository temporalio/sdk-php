<?php

declare(strict_types=1);

namespace App;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ParentWorkflow
{
    #[WorkflowMethod('Parent')]
    public function run(string $name)
    {
        $child = Workflow::newChildWorkflowStub(ChildWorkflow::class);
        $handle = $child->run($name);
        yield $child->unblock('go');

        return 'Hello ' . $name . ' from parent; ' . yield $handle;
    }
}
