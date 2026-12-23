<?php

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReturnTypeWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return $this->count();
    }

    private function count(): int
    {
        return '5';
    }
}
