<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LoggerIncrementWorkflow
{
    #[WorkflowMethod('LoggerIncrement')]
    public function run()
    {
        $count = 0;
        Workflow::getLogger()->info('next', [$count++]);
        if ($count > 0) {
            yield Workflow::timer(1);
        }

        return $count;
    }
}
