<?php

declare(strict_types=1);

namespace App\Messages;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LateSignalWorkflow
{
    private int $total = 0;

    #[WorkflowMethod('LateSignal')]
    public function run()
    {
        yield Workflow::timer(1);
        $factor = 10;
        Workflow::registerSignal('add', function (int $value) use ($factor) {
            $this->total += $value * $factor;
        });
        $factor = 20;
        Workflow::registerSignal('tick', fn() => $this->total += $factor);
        yield Workflow::await(fn() => $this->total > 9);

        return $this->total;
    }
}
