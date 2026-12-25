<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReferenceConditionWorkflow
{
    #[WorkflowMethod('ReferenceCondition')]
    public function run()
    {
        $r = [];
        $x = 1;
        if ($this->take($x) && $x === 2) {
            $r[] = 'a';
        }
        $y = $this->take($x) ? $x : 0;
        $r[] = $y;
        while ($this->less($x)) {
            $r[] = $x;
        }
        $kind = match (true) {
            $this->less($x) => 'less',
            $x > 100 => 'big',
            default => 'other',
        };
        $r[] = $kind;
        yield Workflow::timer(1);

        return [$r, $x];
    }

    private function take(int &$value): bool
    {
        $value++;

        return true;
    }

    private function less(int &$value): bool
    {
        $value += 2;

        return $value < 10;
    }
}
