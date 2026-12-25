<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SpreadNullWorkflow
{
    #[WorkflowMethod]
    public function run(?array $items)
    {
        return [...$items];
    }
}
