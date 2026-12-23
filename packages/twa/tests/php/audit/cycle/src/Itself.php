<?php

declare(strict_types=1);

namespace Example\Cycle;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
class Itself extends Itself
{
    #[WorkflowMethod]
    public function run()
    {
        return 1;
    }
}
