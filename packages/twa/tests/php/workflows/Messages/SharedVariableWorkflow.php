<?php

declare(strict_types=1);

namespace App\Messages;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SharedVariableWorkflow
{
    #[WorkflowMethod('SharedVariable')]
    public function run()
    {
        $sum = 0;
        $first = 10;
        $drop = function (int $value) use (&$sum, $first): void {
            $sum -= $value + $first;
            $first = 0;
        };
        Workflow::registerSignal('add', function (int $value) use (&$sum): void {
            $sum += $value;
            $double = function () use (&$sum): void { $sum *= 2; };
            $double();
        });
        Workflow::registerSignal('drop', $drop);
        Workflow::registerQuery('sum', fn(): int => $sum);
        Workflow::registerQuery('shared', function () use (&$sum): int { return $sum; });
        yield Workflow::await(fn() => $sum !== 0);
        $seen = $sum;
        yield Workflow::timer(1);

        return [$seen, $sum];
    }
}
