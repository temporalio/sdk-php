<?php

declare(strict_types=1);

namespace App;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class WestParentWorkflow
{
    #[WorkflowMethod('Parent')]
    public function run(string $name)
    {
        $child = Workflow::newChildWorkflowStub(ChildWorkflow::class, Workflow\ChildWorkflowOptions::new()->withNamespace('west'));
        $handle = $child->run($name);
        yield $child->unblock('go');

        return 'Hello ' . $name . ' from parent; ' . yield $handle;
    }
}
