<?php

declare(strict_types=1);

namespace App\Limits;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CarbonTimerRangeWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::timer(\Carbon\CarbonInterval::days(100000));
    }
}
