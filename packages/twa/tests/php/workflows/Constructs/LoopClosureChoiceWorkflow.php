<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LoopClosureChoiceWorkflow
{
    private ?\Closure $change = null;

    private int $total = 0;

    #[WorkflowMethod('LoopClosureChoice')]
    public function run()
    {
        $rows = [3, 4];
        yield Workflow::timer(1);
        for ($i = 0; $i < 2; ++$i) {
            $this->change = $i === 0
                ? function (int $number) use ($i): void {
                    $this->total += $number + $i;
                }
                : function (int $number) use ($i): void {
                    $this->total *= $number + $i;
                };
            $this->apply($rows, $i);
        }

        return $this->total;
    }

    private function apply(array $rows, int $i): void
    {
        ($this->change)($rows[$i]);
    }
}
