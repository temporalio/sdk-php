<?php

namespace Example;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Remainder
{
    #[WorkflowMethod]
    public function run(int $divisor)
    {
        return 10 % $divisor;
    }
}
