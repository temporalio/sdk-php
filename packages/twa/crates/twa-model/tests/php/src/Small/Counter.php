<?php

declare(strict_types=1);

namespace Example\Small;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Counter
{
    private int $rounds = 0;

    #[WorkflowMethod]
    public function run()
    {
        while (true) {
            $this->rounds++;
            yield Workflow::timer(1);
        }
    }
}
