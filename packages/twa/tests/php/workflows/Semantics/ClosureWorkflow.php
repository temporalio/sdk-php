<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ClosureWorkflow
{
    #[WorkflowMethod('Closure')]
    public function run()
    {
        $value = 1;
        $copy = fn() => $value;
        $nested = fn() => (fn() => $value)();
        $local = function () use ($value) {
            ++$value;
            $other = 10;

            return $value + $other;
        };
        $increment = function () use (&$value) {
            ++$value;
        };
        $value = 2;
        $other = 5;
        $increment();
        $increment();

        return [$copy(), $nested(), $local(), $local(), $value, $other];
    }
}
