<?php

declare(strict_types=1);

namespace App\Limits;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class KeyRangeWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return ['3000000000' => 1];
    }
}
