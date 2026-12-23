<?php

declare(strict_types=1);

namespace App\Docblock;

use Carbon\CarbonInterval;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class IntervalWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $wait = CarbonInterval::minutes(30);
        yield Workflow::timer($wait);

        return 'done';
    }
}
