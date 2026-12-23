<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CountOfNumberWorkflow
{
    private int $count = 2;

    #[WorkflowMethod]
    public function run()
    {
        return count($this->count);
    }
}
