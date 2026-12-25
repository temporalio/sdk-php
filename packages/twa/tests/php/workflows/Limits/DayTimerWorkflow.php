<?php

declare(strict_types=1);

namespace App\Limits;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DayTimerWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::timer(\Carbon\CarbonInterval::days(9223372036854775807));
    }
}
