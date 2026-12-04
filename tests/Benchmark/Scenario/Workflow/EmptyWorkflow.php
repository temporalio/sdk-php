<?php

declare(strict_types=1);

namespace Temporal\Tests\Benchmark\Scenario\Workflow;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class EmptyWorkflow
{
    #[WorkflowMethod]
    public function handle(string $payload): string
    {
        return $payload;
    }
}
