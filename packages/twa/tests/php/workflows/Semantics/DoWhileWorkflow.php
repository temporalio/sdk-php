<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DoWhileWorkflow
{
    #[WorkflowMethod('DoWhile')]
    public function run()
    {
        $count = 0;
        do {
            ++$count;
            if ($count === 2) {
                continue;
            }
            yield Workflow::timer(1);
        } while ($count < 3);

        return $count;
    }
}
