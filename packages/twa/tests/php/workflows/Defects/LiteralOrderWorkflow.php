<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LiteralOrderWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $i = 0;
        $first = [$i => $i++];
        $j = 0;
        $second = [$j => [$j => $j++]];
        $k = 0;
        $third = [$k + 0 => $k++, $k => $k++];

        return [$first, $second, $third];
    }
}
