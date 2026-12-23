<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Workflow;

#[Workflow\WorkflowInterface]
final class ShopDynamic
{
    #[Workflow\WorkflowMethod('Flow')]
    public function run(string $id)
    {
        yield Workflow::executeChildWorkflow('Shop', [], Workflow\ChildWorkflowOptions::new()->withWorkflowId($id), 'int');
    }
}
