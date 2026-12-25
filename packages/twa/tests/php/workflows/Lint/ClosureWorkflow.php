<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ClosureWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return yield Workflow::async(function () {
            return \array_map(static fn(int $value): int => $value * mt_rand(), [1, 2]);
        });
    }
}
