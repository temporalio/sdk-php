<?php

declare(strict_types=1);

namespace Example\Small;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Clocks
{
    #[WorkflowMethod]
    public function run()
    {
        $times = [];
        while (\count($times) < 4) {
            $times[] = Workflow::now();
            yield Workflow::timer(1);
        }

        return $times;
    }
}
