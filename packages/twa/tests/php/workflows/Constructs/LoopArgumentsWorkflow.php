<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LoopArgumentsWorkflow
{
    private int $position = 0;

    private int $total = 0;

    #[WorkflowMethod('LoopArguments')]
    public function run()
    {
        $rows = [3, 4];
        yield Workflow::timer(1);
        $results = [];
        for ($i = 0; $i < 2; ++$i) {
            $sum = 0;
            $base = $i;
            $add = function (int $left, int $right) use (&$sum, $base): void {
                $sum += $left * 100 + $right * 10 + $base;
            };
            $add($rows[$i], $this->next());
            $add($this->next(), $rows[$i]);
            $results[] = $sum;
        }

        return $results;
    }

    private function next(): int
    {
        return ++$this->position;
    }
}
