<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ClosureThisWorkflow
{
    #[WorkflowMethod('ClosureThis')]
    public function run()
    {
        $adder = (new ClosureCounter(4))->adder();

        return yield from $this->call($adder);
    }

    private function call(\Closure $adder): \Generator
    {
        yield Workflow::timer(1);

        return $adder(3);
    }
}
