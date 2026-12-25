<?php

declare(strict_types=1);

namespace App\OperationNames;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class PartlyKnownWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $steps = ['charge', yield Workflow::executeActivity('choose')];

        for ($index = 0; $index < 1; $index++) {
            yield Workflow::executeActivity($steps[$index], [$steps[$index]]);
        }
    }
}
