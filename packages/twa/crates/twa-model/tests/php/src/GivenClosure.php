<?php

namespace Example;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class GivenClosure
{
    #[WorkflowMethod]
    public function run()
    {
        return absent_outer(static fn() => absent_inner());
    }
}
