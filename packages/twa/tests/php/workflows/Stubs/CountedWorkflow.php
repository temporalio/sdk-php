<?php

declare(strict_types=1);

namespace App\Stubs;

use Temporal\Workflow\QueryMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CountedWorkflow
{
    #[WorkflowMethod]
    public function run(): int
    {
        return 1;
    }

    #[QueryMethod]
    public function count(): int
    {
        return 1;
    }
}
