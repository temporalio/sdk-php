<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SharedReferenceWorkflow
{
    private ?\Closure $add = null;

    #[WorkflowMethod('SharedReference')]
    public function run(int $total)
    {
        $first = $this->counter(10);
        $second = $this->counter(20);
        $this->add = static function (int $value) use (&$total): int {
            $total += $value;

            return $total;
        };
        $sum = 0;
        \array_map(static function (int $value) use (&$sum): void {
            $sum += $value;
        }, [1, 2, 3]);
        $results = [$this->call($first), $this->call($second), $this->call($first), $this->change(4), $sum];
        yield Workflow::async(function (): \Generator {
            yield Workflow::timer(1);
            $this->change(5);
        });
        $results[] = $total;

        return $results;
    }

    private function counter(int $start): \Closure
    {
        return static function () use (&$start): int {
            $start++;

            return $start;
        };
    }

    private function call(\Closure $counter): int
    {
        return $counter();
    }

    private function change(int $value): int
    {
        return ($this->add)($value);
    }
}
