<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CallableWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $clock = time(...);
        $unused = unusedClock(...);
        return [$clock(), array_map(\getdate(...), [null])];
    }
}

function unusedClock()
{
    return rand();
}
