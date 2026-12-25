<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ShiftWithoutArgumentWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return array_shift();
    }
}
