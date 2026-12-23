<?php

declare(strict_types=1);

namespace App\Lint;

use Carbon\CarbonImmutable;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class WallClockWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $times = [\time(), mktime(), mktime(1, 2, 3)];
        $dates = [new \DateTimeImmutable(), new \DateTime('now'), new \DateTime('2024-01-01T00:00:00Z')];
        $now = CarbonImmutable::now();

        return [$times, $dates, $now, Workflow::now()];
    }
}
