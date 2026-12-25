<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LoopNestedClosureWorkflow
{
    #[WorkflowMethod('LoopNestedClosure')]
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
            $twice = function (int $number) use ($add, $rows, $i): void {
                $add($number);
                $add($rows[$i]);
            };
            $twice($rows[$i]);
            $this->call($twice, $rows, $i);
            $results[] = $sum;
        }

        return $results;
    }

    private function call(\Closure $twice, array $rows, int $i): void
    {
        $twice($rows[$i]);
    }
}
