<?php

declare(strict_types=1);

namespace App\Messages;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LateQueryWorkflow
{
    private int $total = 1;

    #[WorkflowMethod('LateQuery')]
    public function run()
    {
        yield Workflow::timer(1);
        $step = 10;
        Workflow::registerQuery('total', fn(int $extra) => $this->total + $step + $extra);
        $step = 20;
        yield Workflow::timer(1);
        $this->total = 2;
        yield Workflow::timer(1);
    }
}
