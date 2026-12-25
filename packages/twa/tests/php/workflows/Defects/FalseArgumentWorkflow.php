<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FalseArgumentWorkflow
{
    #[WorkflowMethod]
    public function run(false $flag)
    {
        return $flag;
    }
}
