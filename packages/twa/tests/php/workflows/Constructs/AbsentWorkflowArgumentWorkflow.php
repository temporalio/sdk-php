<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AbsentWorkflowArgumentWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        \Vendor\Absent\Log::error(['value' => $this]);
    }
}
