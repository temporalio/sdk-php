<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RateWorkflow
{
    #[WorkflowMethod]
    public function run(float $rate)
    {
        return $rate === 1;
    }
}
