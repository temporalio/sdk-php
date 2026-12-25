<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class EndContinue
{
    #[WorkflowMethod('Flow')]
    public function run()
    {
        return yield Workflow::continueAsNew('Flow', [3]);
    }
}
