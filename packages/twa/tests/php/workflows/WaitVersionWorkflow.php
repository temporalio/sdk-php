<?php

declare(strict_types=1);

namespace App;

use Temporal\Workflow;

#[Workflow\WorkflowInterface]
final class WaitVersionWorkflow
{
    #[Workflow\WorkflowMethod('WaitVersion')]
    public function run()
    {
        yield Workflow::getVersion('X', 1, 1);
        yield Workflow::await(fn() => false);
    }
}
