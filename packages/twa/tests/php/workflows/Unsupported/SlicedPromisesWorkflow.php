<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SlicedPromisesWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $promises = [Workflow::timer(1), Workflow::timer(2)];
        $first = array_slice($promises, 0, 1);

        return yield $first[0];
    }
}
