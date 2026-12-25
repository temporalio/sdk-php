<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AssignmentOrderWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $first = [0, 0, 0];
        $i = 0;
        $first[$i + 0] = ($i = 1);
        $second = [0, 0, 0];
        $j = 0;
        $second[$j++] = $j;
        $third = [0, 0, 0];
        $k = 0;
        $third[$k] = $k++;

        return [$first, $second, $third];
    }
}
