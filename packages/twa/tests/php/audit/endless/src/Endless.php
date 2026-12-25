<?php

declare(strict_types=1);

namespace Example\Endless;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Endless
{
    #[WorkflowMethod]
    public function run()
    {
        while (true) {
            yield Workflow::timer(1);
        }
    }
}
