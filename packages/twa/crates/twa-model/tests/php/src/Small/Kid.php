<?php

declare(strict_types=1);

namespace Example\Small;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Kid
{
    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::timer(1);
    }
}
