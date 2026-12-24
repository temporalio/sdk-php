<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReferenceOperandWorkflow
{
    #[WorkflowMethod('ReferenceOperand')]
    public function run()
    {
        $r = [];
        $x = 1;
        $r[] = $x + $this->take($x);
        $r[] = $this->take($x) + $x;
        $r[] = [$x, $this->take($x), $x];
        $r[] = $this->sum($x, $this->take($x), $x);
        yield Workflow::timer(1);

        return $r;
    }

    private function take(int &$value): int
    {
        return ++$value;
    }

    private function sum(int $a, int $b, int $c): array
    {
        return [$a, $b, $c];
    }
}
