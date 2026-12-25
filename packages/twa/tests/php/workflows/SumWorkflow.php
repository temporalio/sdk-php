<?php

declare(strict_types=1);

namespace App;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SumWorkflow
{
    #[WorkflowMethod('Sum')]
    public function run(): int
    {
        return 1 + 1;
    }
}
