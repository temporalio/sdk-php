<?php

namespace Example;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Sum
{
    #[WorkflowMethod]
    public function run(): int
    {
        return 1 + 1;
    }
}
