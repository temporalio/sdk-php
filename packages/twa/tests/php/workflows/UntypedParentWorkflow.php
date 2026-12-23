<?php

declare(strict_types=1);

namespace App;

use Temporal\Workflow;
use Temporal\Workflow\ChildWorkflowOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UntypedParentWorkflow
{
    #[WorkflowMethod('UntypedParent')]
    public function run(string $name)
    {
        $child = Workflow::newUntypedChildWorkflowStub('Child', ChildWorkflowOptions::new());
        $handle = $child->execute([$name], 'string');
        yield $child->signal('unblock', ['go']);

        return 'Hello ' . $name . ' from parent; ' . yield $handle;
    }
}
