<?php

namespace Example;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LateProperty
{
    #[WorkflowMethod]
    public function run()
    {
        $this->late = $this->late === null ? 1 : 2;
        yield Workflow::timer($this->late);

        return 7 % ($this->late - 2);
    }
}
