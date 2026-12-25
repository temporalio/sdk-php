<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

const TIMERS = 2;
\define('GREETING', 'Hello');

#[WorkflowInterface]
final class ConstantWorkflow
{
    #[WorkflowMethod('Constant')]
    public function run()
    {
        for ($i = 0; $i < TIMERS; ++$i) {
            yield Workflow::timer(1);
        }

        return GREETING;
    }
}
