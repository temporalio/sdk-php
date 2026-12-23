<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UncaughtNamedWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::timer(1);

        return $this->pair(1, 2, b: 3);
    }

    private function pair(int $a, int $b): int
    {
        return $a * 10 + $b;
    }
}
