<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LoopCaptureValueWorkflow
{
    private int $total = 0;

    #[WorkflowMethod('LoopCaptureValue')]
    public function run()
    {
        $rows = [3, 4];
        yield Workflow::timer(1);
        $results = [];
        for ($i = 0; $i < 2; ++$i) {
            $base = $i * 10;
            $add = function (int $number) use ($base): void {
                $this->total += $base + $number;
            };
            $base = 100;
            $add($rows[$i]);
            $results[] = $this->total;
        }

        return $results;
    }
}
