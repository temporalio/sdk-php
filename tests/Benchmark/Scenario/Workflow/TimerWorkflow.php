<?php

declare(strict_types=1);

namespace Temporal\Tests\Benchmark\Scenario\Workflow;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TimerWorkflow
{
    #[WorkflowMethod]
    public function handle(int $count): \Generator
    {
        for ($i = 0; $i < $count; $i++) {
            yield Workflow::timer(60);
        }

        return $count;
    }
}
