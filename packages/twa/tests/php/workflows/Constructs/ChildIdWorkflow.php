<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\ChildWorkflowOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ChildIdWorkflow
{
    #[WorkflowMethod('ChildId')]
    public function run(string $name)
    {
        $id = Workflow::getInfo()->execution->getID() . '_child';
        $child = Workflow::newUntypedChildWorkflowStub('Child', ChildWorkflowOptions::new()->withWorkflowId($id));

        return yield $child->execute([$name], 'string');
    }
}
