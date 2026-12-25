<?php

declare(strict_types=1);

namespace Example;

use Temporal\Workflow\WorkflowInterface;

#[WorkflowInterface]
final class EmptyWorkflow
{
    public function run()
    {
        return 1;
    }
}
