<?php

declare(strict_types=1);

namespace Example\Cycle;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Catching
{
    #[WorkflowMethod]
    public function run()
    {
        try {
            yield Workflow::timer(1);
        } catch (Broken $exception) {
            return 2;
        }

        return 1;
    }
}
