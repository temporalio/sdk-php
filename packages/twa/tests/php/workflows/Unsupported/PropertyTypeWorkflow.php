<?php

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class PropertyTypeWorkflow
{
    private int $count = 0;

    #[WorkflowMethod]
    public function run()
    {
        $this->count = 'x';

        return $this->count;
    }
}
