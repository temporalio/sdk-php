<?php

declare(strict_types=1);

namespace Example\Eight;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Seven
{
    #[WorkflowMethod]
    public function run()
    {
        return 1;
    }
}
