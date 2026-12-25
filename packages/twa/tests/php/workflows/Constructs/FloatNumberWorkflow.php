<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FloatNumberWorkflow
{
    #[WorkflowMethod('FloatNumber')]
    public function run(int $count)
    {
        $rate = 1.5;

        return [$rate, $rate * $count, (float) $count, -0.25];
    }
}
