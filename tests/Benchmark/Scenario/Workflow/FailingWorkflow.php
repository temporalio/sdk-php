<?php

declare(strict_types=1);

namespace Temporal\Tests\Benchmark\Scenario\Workflow;

use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FailingWorkflow
{
    #[WorkflowMethod]
    public function handle(string $payload): never
    {
        throw new ApplicationFailure($payload, 'BenchFailure', true);
    }
}
