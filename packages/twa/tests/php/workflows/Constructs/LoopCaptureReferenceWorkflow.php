<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LoopCaptureReferenceWorkflow
{
    #[WorkflowMethod('LoopCaptureReference')]
    public function run()
    {
        $rows = [3, 4];
        yield Workflow::timer(1);
        $results = [];
        for ($i = 0; $i < 2; ++$i) {
            $sum = 0;
            $add = function (int $number) use (&$sum): void {
                $sum += $number;
            };
            $add($rows[$i]);
            $results[] = $sum;
        }

        return $results;
    }
}
