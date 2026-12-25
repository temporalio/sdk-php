<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Workflow;

#[Workflow\WorkflowInterface]
final class ShopGenerated
{
    #[Workflow\WorkflowMethod('Flow')]
    public function run()
    {
        yield Workflow::executeChildWorkflow('Shop', [], null, 'int');
    }
}
