<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ClosureArgumentWorkflow
{
    #[WorkflowMethod('ClosureArgument')]
    public function run(int $delay)
    {
        $seconds = yield (new LazyTimer(fn() => $delay))();

        return $seconds;
    }
}
