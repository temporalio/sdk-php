<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Workflow;

#[Workflow\WorkflowInterface]
final class ShopWest
{
    #[Workflow\WorkflowMethod('Flow')]
    public function run()
    {
        yield Workflow::executeChildWorkflow('Shop', [], Workflow\ChildWorkflowOptions::new()->withWorkflowId('west'), 'int');
    }
}
