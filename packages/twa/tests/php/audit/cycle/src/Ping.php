<?php

declare(strict_types=1);

namespace Example\Cycle;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
class Ping extends Pong
{
    #[WorkflowMethod]
    public function run()
    {
        return 1;
    }
}
