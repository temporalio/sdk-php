<?php

declare(strict_types=1);

namespace Example;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
interface CleanWorkflowInterface
{
    #[WorkflowMethod]
    public function run();
}

final class Clean implements CleanWorkflowInterface
{
    public function run()
    {
        return 1;
    }
}
