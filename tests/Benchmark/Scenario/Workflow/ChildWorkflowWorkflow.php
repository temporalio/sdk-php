<?php

declare(strict_types=1);

namespace Temporal\Tests\Benchmark\Scenario\Workflow;

use Temporal\Workflow;
use Temporal\Workflow\ChildWorkflowOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ChildWorkflowWorkflow
{
    #[WorkflowMethod]
    public function handle(int $count, string $payload): \Generator
    {
        for ($i = 0; $i < $count; $i++) {
            $payload = yield Workflow::executeChildWorkflow('EmptyWorkflow', [$payload], ChildWorkflowOptions::new());
        }

        return $payload;
    }
}
