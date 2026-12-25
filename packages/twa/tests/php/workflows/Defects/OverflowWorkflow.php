<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class OverflowWorkflow
{
    #[WorkflowMethod]
    public function run(int $step)
    {
        return \is_int(9223372036854775807 + $step);
    }
}
